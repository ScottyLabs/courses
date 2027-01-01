//! Fetch authenticated FCE ciphertext and keep decrypted CSV in a private temporary file.
use std::{
    io::{Read, Write},
    time::Duration,
};

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const DEFAULT_MANIFEST: &str = "https://cdn.scottylabs.org/courses/sources/fce/latest.json";
const CONTEXT: &[u8] = b"courses-fce-source-v1";
const MAX_BYTES: usize = 128 * 1024 * 1024;

#[derive(Deserialize)]
struct Source {
    id: String,
    url: String,
    sha256: String,
    bytes: usize,
    plain_sha256: String,
    plain_bytes: usize,
    rows: usize,
}

pub fn fetch() -> Result<tempfile::NamedTempFile> {
    let key = STANDARD.decode(
        std::env::var("CATALOG_ENCRYPTION_KEY")
            .context("CATALOG_ENCRYPTION_KEY is required to decrypt the CDN FCE source")?,
    )?;
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| anyhow::anyhow!("Catalog key must be 32 bytes"))?;
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()?;
    let url = std::env::var("FCE_MANIFEST_URL").unwrap_or_else(|_| DEFAULT_MANIFEST.into());
    let source: Source = serde_json::from_slice(&download(&client, &url, 64 * 1024)?)?;
    ensure!(
        (28..=MAX_BYTES).contains(&source.bytes),
        "Invalid encrypted FCE size"
    );
    let encrypted = download(&client, &source.url, source.bytes)?;
    let plain = decrypt(&cipher, &encrypted, &source)?;
    let mut file = tempfile::NamedTempFile::new()?;
    file.write_all(&plain)?;
    file.flush()?;
    tracing::info!(release = %source.id, rows = source.rows, "Fetched and decrypted verified FCE source");
    Ok(file)
}

fn download(client: &reqwest::blocking::Client, url: &str, limit: usize) -> Result<Vec<u8>> {
    ensure!(
        url.starts_with("https://"),
        "FCE source downloads require HTTPS"
    );
    let response = client
        .get(url)
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()?
        .error_for_status()
        .context("FCE source unavailable; publish the encrypted source first")?;
    ensure!(
        response.url().scheme() == "https",
        "FCE download redirected away from HTTPS"
    );
    let mut bytes = Vec::new();
    response.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() <= limit, "FCE download exceeded its size limit");
    Ok(bytes)
}

fn decrypt(cipher: &Aes256Gcm, encrypted: &[u8], source: &Source) -> Result<Vec<u8>> {
    ensure!(
        encrypted.len() >= 28 && encrypted.len() == source.bytes,
        "FCE ciphertext size mismatch"
    );
    ensure!(
        format!("{:x}", Sha256::digest(encrypted)) == source.sha256,
        "FCE ciphertext checksum mismatch"
    );
    ensure!(
        (1..=MAX_BYTES).contains(&source.plain_bytes),
        "Invalid FCE plaintext size"
    );
    let nonce = Nonce::from(<[u8; 12]>::try_from(&encrypted[..12])?);
    let compressed = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: &encrypted[12..],
                aad: CONTEXT,
            },
        )
        .map_err(|_| anyhow::anyhow!("FCE source authentication failed"))?;
    let mut plain = Vec::new();
    flate2::read::GzDecoder::new(compressed.as_slice())
        .take(source.plain_bytes as u64 + 1)
        .read_to_end(&mut plain)?;
    ensure!(
        plain.len() == source.plain_bytes
            && format!("{:x}", Sha256::digest(&plain)) == source.plain_sha256,
        "FCE plaintext checksum mismatch"
    );
    let mut csv = csv::Reader::from_reader(plain.as_slice());
    for field in [
        "Year",
        "Semester",
        "Course ID",
        "Section",
        "Instructor",
        "# Responses",
        "Total # Students",
        "Overall course rate",
        "Hrs Per Week",
    ] {
        ensure!(
            csv.headers()?.iter().any(|column| column == field),
            "Invalid FCE CSV headers"
        );
    }
    let rows = csv
        .records()
        .try_fold(0usize, |n, row| row.map(|_| n + 1))?;
    ensure!(
        rows > 0 && rows == source.rows,
        "FCE source row count mismatch"
    );
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authenticates_source_and_rejects_tampering_wrong_keys_and_wrong_sizes() {
        let plain = b"Year,Semester,Course ID,Section,Instructor,# Responses,Total # Students,Overall course rate,Hrs Per Week\n2026,Spring,15112,A,Example,4,10,4.5,8\n";
        let cipher = Aes256Gcm::new_from_slice(&[7; 32]).unwrap();
        let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gzip.write_all(plain).unwrap();
        let compressed = gzip.finish().unwrap();
        let mut encrypted = vec![2; 12];
        encrypted.extend(
            cipher
                .encrypt(
                    &Nonce::from([2u8; 12]),
                    Payload {
                        msg: &compressed,
                        aad: CONTEXT,
                    },
                )
                .unwrap(),
        );
        let mut source = Source {
            id: "test".into(),
            url: String::new(),
            sha256: format!("{:x}", Sha256::digest(&encrypted)),
            bytes: encrypted.len(),
            plain_sha256: format!("{:x}", Sha256::digest(plain)),
            plain_bytes: plain.len(),
            rows: 1,
        };
        assert_eq!(decrypt(&cipher, &encrypted, &source).unwrap(), plain);
        assert!(
            decrypt(
                &Aes256Gcm::new_from_slice(&[8; 32]).unwrap(),
                &encrypted,
                &source
            )
            .is_err()
        );
        source.plain_bytes += 1;
        assert!(decrypt(&cipher, &encrypted, &source).is_err());
        source.plain_bytes -= 1;
        encrypted[15] ^= 1;
        assert!(decrypt(&cipher, &encrypted, &source).is_err());
    }
}
