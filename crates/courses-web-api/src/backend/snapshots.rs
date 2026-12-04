//! Revalidated browser snapshots. Identities belong to one immutable release.
use super::*;
use axum::http::HeaderMap;

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;

pub(super) struct SnapshotIdentity {
    hash: String,
    bytes: u64,
    gzip_hash: String,
    gzip_bytes: u64,
}

fn unavailable(_: impl std::fmt::Display) -> ApiError {
    ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "Catalog unavailable".into(),
    )
}

pub(super) fn identity(b: &Backend, member: bool) -> Result<&SnapshotIdentity, ApiError> {
    let slot = &b.snapshot_ids[usize::from(member)];
    if let Some(value) = slot.get() {
        return Ok(value);
    }
    let audience = if member { "member" } else { "public" };
    let (hash, bytes) = hash_file(&b.catalog.join(format!("{audience}-browser.sqlite")))?;
    let (gzip_hash, gzip_bytes) =
        hash_file(&b.catalog.join(format!("{audience}-browser.sqlite.gz")))?;
    let value = SnapshotIdentity {
        hash,
        bytes,
        gzip_hash,
        gzip_bytes,
    };
    // Startup warms both slots; concurrent first reads may calculate the same identity.
    let _ = slot.set(value);
    Ok(slot.get().unwrap())
}

fn hash_file(path: &std::path::Path) -> Result<(String, u64), ApiError> {
    let mut file = std::fs::File::open(path).map_err(unavailable)?;
    let mut digest = Sha256::new();
    let bytes = std::io::copy(&mut file, &mut digest).map_err(unavailable)?;
    Ok((format!("{:x}", digest.finalize()), bytes))
}

fn metadata(b: &Backend, member: bool) -> ApiResult {
    let id = identity(b, member)?;
    Ok(Json(
        json!({"hash":id.hash,"bytes":id.bytes,"gzip_hash":id.gzip_hash,
        "gzip_bytes":id.gzip_bytes,"format":"sqlite","schema_version":1,
        "audience":if member {"member"} else {"public"}}),
    ))
}

pub async fn version(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    metadata(&b, audience(&user)?)
}

pub async fn member_version(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    require(user)?;
    metadata(&b, true)
}

// Explicit gzip files have no Content-Encoding, so fetch preserves compressed bytes for application-managed storage instead of expanding the HTTP cache entry.
pub async fn gzip_binary(
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    gzip_snapshot(&b, false, &q).await
}

pub async fn member_gzip_binary(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> Result<Response, ApiError> {
    require(user)?;
    gzip_snapshot(&b, true, &q).await
}

async fn gzip_snapshot(
    b: &Backend,
    member: bool,
    q: &HashMap<String, String>,
) -> Result<Response, ApiError> {
    let id = identity(b, member)?;
    if q.get("hash") != Some(&id.gzip_hash) {
        return Err(ApiError(
            StatusCode::CONFLICT,
            "Catalog release changed; fetch its version again".into(),
        ));
    }
    let audience = if member { "member" } else { "public" };
    let bytes = tokio::fs::read(b.catalog.join(format!("{audience}-browser.sqlite.gz")))
        .await
        .map_err(unavailable)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/gzip"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        bytes,
    )
        .into_response())
}

pub async fn binary(
    Extension(b): Extension<Backend>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    browser_snapshot(&b, false, &headers).await
}

pub async fn member_binary(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    // Authorization must precede conditional handling, including on cache hits.
    require(user)?;
    browser_snapshot(&b, true, &headers).await
}

fn matches(headers: &HeaderMap, etag: &str) -> bool {
    headers.get_all(header::IF_NONE_MATCH).iter().any(|value| {
        value.to_str().is_ok_and(|tags| {
            tags.split(',').any(|tag| {
                let tag = tag.trim();
                tag == "*" || tag.strip_prefix("W/").unwrap_or(tag) == etag
            })
        })
    })
}

async fn browser_snapshot(
    b: &Backend,
    member: bool,
    headers: &HeaderMap,
) -> Result<Response, ApiError> {
    // Weak ETags identify the decoded SQLite content across gzip representations.
    let etag = format!("W/\"{}\"", identity(b, member)?.hash);
    let mut response = if matches(headers, etag.strip_prefix("W/").unwrap()) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let audience = if member { "member" } else { "public" };
        let bytes = tokio::fs::read(b.catalog.join(format!("{audience}-browser.sqlite.gz")))
            .await
            .map_err(unavailable)?;
        (
            [
                (header::CONTENT_TYPE, "application/vnd.sqlite3"),
                (header::CONTENT_ENCODING, "gzip"),
            ],
            bytes,
        )
            .into_response()
    };
    response
        .headers_mut()
        .insert(header::ETAG, etag.parse().unwrap());
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        if member {
            "private, no-cache"
        } else {
            "public, no-cache"
        }
        .parse()
        .unwrap(),
    );
    response
        .headers_mut()
        .insert(header::VARY, "Accept-Encoding".parse().unwrap());
    Ok(response)
}
