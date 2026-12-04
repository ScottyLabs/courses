//! Install and refresh authenticated catalog generations outside the static root.
//!
//! Releases on the CDN are AES-256-GCM ciphertext, never plaintext member data.
//! The publisher advances latest.json only after uploading a complete generation.
use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use anyhow::{Context, Result, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Read,
    path::{Path, PathBuf},
};

const FILES: [&str; 6] = [
    "public.sqlite",
    "member.sqlite",
    "public-browser.sqlite",
    "member-browser.sqlite",
    "public-browser.sqlite.gz",
    "member-browser.sqlite.gz",
];
const DEFAULT_MANIFEST_URL: &str = "https://cdn.scottylabs.org/courses/sqlite-releases/latest.json";

/// Each request clones one backend snapshot, so a refresh cannot mix generations.
pub fn watch(
    backend: crate::backend::Backend,
    user_path: String,
) -> std::sync::Arc<std::sync::RwLock<crate::backend::Backend>> {
    let current = std::sync::Arc::new(std::sync::RwLock::new(backend));
    if std::env::var_os("CATALOG_DIR").is_none() {
        let target = current.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                let result: Result<()> = async {
                    let path = prepare(&user_path).await?;
                    if activate(&target, path)? {
                        tracing::info!("Activated updated S3 catalog release");
                    }
                    Ok(())
                }
                .await;
                if let Err(error) = result {
                    tracing::warn!(%error, "Catalog refresh failed; retaining current release");
                }
            }
        });
    }
    current
}

pub(crate) fn activate(
    current: &std::sync::RwLock<crate::backend::Backend>,
    path: PathBuf,
) -> Result<bool> {
    let mut next = current.read().unwrap().clone();
    if next.catalog == path {
        return Ok(false);
    }
    next.set_catalog(path);
    next.ready()
        .map_err(|e| anyhow::anyhow!("Catalog not ready: {}", e.1))?;
    *current.write().unwrap() = next;
    Ok(true)
}

#[derive(Deserialize)]
struct Release {
    id: String,
    files: BTreeMap<String, Artifact>,
}
#[derive(Deserialize)]
struct Artifact {
    url: String,
    sha256: String,
    bytes: usize,
    plain_sha256: String,
    plain_bytes: usize,
}

pub async fn prepare(user_path: &str) -> Result<PathBuf> {
    if let Ok(path) = std::env::var("CATALOG_DIR") {
        return Ok(path.into());
    }
    let root = Path::new(user_path)
        .parent()
        .context("User database path must have a parent")?
        .join("catalogs");
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(45))
        .build()?;
    let manifest_url =
        std::env::var("CATALOG_MANIFEST_URL").unwrap_or_else(|_| DEFAULT_MANIFEST_URL.into());
    if !manifest_url.starts_with("https://") {
        bail!("Catalog manifest requires HTTPS");
    }
    let release = fetch_release(&client, &manifest_url).await?;
    install(&root, &release, &client).await
}

async fn fetch_release(client: &reqwest::Client, url: &str) -> Result<Release> {
    client
        .get(url)
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await?
        .error_for_status()
        .context("Catalog manifest unavailable; publish a catalog release first")?
        .json()
        .await
        .context("Invalid catalog manifest")
}

async fn install(root: &Path, release: &Release, client: &reqwest::Client) -> Result<PathBuf> {
    // A remote release ID must never be interpreted as a path.
    uuid::Uuid::parse_str(&release.id).context("Invalid catalog release ID")?;
    for name in FILES {
        let artifact = release
            .files
            .get(name)
            .context("Incomplete release manifest")?;
        if !artifact.url.starts_with("https://") {
            bail!("Catalog download requires HTTPS");
        }
    }
    let dest = root.join(&release.id);
    if dest.join("complete").is_file() && FILES.iter().all(|name| dest.join(name).is_file()) {
        return Ok(dest);
    }
    let key = STANDARD.decode(
        std::env::var("CATALOG_ENCRYPTION_KEY").context("CATALOG_ENCRYPTION_KEY is required")?,
    )?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| anyhow::anyhow!("Catalog key must be 32 bytes"))?;
    let stage = root.join(format!(".stage-{}", uuid::Uuid::new_v4()));
    tokio::fs::create_dir_all(&stage).await?;
    let result: Result<()> = async {
        for name in FILES {
            let artifact = release
                .files
                .get(name)
                .context("Incomplete release manifest")?;
            let bytes = client
                .get(&artifact.url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;
            if bytes.len() != artifact.bytes
                || format!("{:x}", Sha256::digest(&bytes)) != artifact.sha256
            {
                bail!("Catalog ciphertext checksum mismatch: {name}");
            }
            let plain = decrypt(&cipher, &bytes, artifact.plain_bytes)?;
            if format!("{:x}", Sha256::digest(&plain)) != artifact.plain_sha256 {
                bail!("Catalog plaintext checksum mismatch: {name}");
            }
            tokio::fs::write(stage.join(name), plain).await?;
        }
        tokio::fs::write(stage.join("complete"), &release.id).await?;
        tokio::fs::rename(&stage, &dest).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_dir_all(&stage).await;
    }
    result?;
    Ok(dest)
}

fn decrypt(cipher: &Aes256Gcm, bytes: &[u8], expected: usize) -> Result<Vec<u8>> {
    if bytes.len() < 28 {
        bail!("Truncated catalog artifact");
    }
    let compressed = cipher
        .decrypt(
            &Nonce::from(<[u8; 12]>::try_from(&bytes[..12]).unwrap()),
            &bytes[12..],
        )
        .map_err(|_| anyhow::anyhow!("Catalog authentication failed"))?;
    let mut output = Vec::new();
    flate2::read::GzDecoder::new(compressed.as_slice())
        .take(expected as u64 + 1)
        .read_to_end(&mut output)?;
    if output.len() != expected {
        bail!("Catalog expanded size mismatch");
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[tokio::test]
    async fn cached_release_rejects_unsafe_ids_and_incomplete_manifests() {
        let root = std::env::temp_dir().join(format!("catalog-cache-{}", uuid::Uuid::new_v4()));
        let mut release = Release {
            id: uuid::Uuid::new_v4().to_string(),
            files: FILES
                .into_iter()
                .map(|name| {
                    (
                        name.into(),
                        Artifact {
                            url: format!("https://cdn.example.test/{name}.enc"),
                            sha256: String::new(),
                            bytes: 0,
                            plain_sha256: String::new(),
                            plain_bytes: 0,
                        },
                    )
                })
                .collect(),
        };
        let dest = root.join(&release.id);
        std::fs::create_dir_all(&dest).unwrap();
        std::fs::write(dest.join("complete"), &release.id).unwrap();
        for name in FILES {
            std::fs::write(dest.join(name), b"cached").unwrap();
        }
        let client = reqwest::Client::new();
        assert_eq!(install(&root, &release, &client).await.unwrap(), dest);
        let artifact = release.files.remove(FILES[0]).unwrap();
        assert!(install(&root, &release, &client).await.is_err());
        release.files.insert(FILES[0].into(), artifact);
        release.id = "../../elsewhere".into();
        assert!(install(&root, &release, &client).await.is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn tampering_wrong_keys_and_wrong_sizes_fail() {
        let cipher = Aes256Gcm::new_from_slice(&[1; 32]).unwrap();
        let mut zip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        zip.write_all(b"catalog").unwrap();
        let mut bytes = vec![2; 12];
        bytes.extend(
            cipher
                .encrypt(&Nonce::from([2u8; 12]), zip.finish().unwrap().as_slice())
                .unwrap(),
        );
        assert_eq!(decrypt(&cipher, &bytes, 7).unwrap(), b"catalog");
        assert!(decrypt(&cipher, &bytes, 8).is_err());
        assert!(decrypt(&Aes256Gcm::new_from_slice(&[3; 32]).unwrap(), &bytes, 7).is_err());
        bytes[15] ^= 1;
        assert!(decrypt(&cipher, &bytes, 7).is_err());
    }
}
