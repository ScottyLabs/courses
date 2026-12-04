use super::*;
use tower::ServiceExt;

fn fixture() -> Backend {
    let b = crate::backend::tests::fixture();
    for audience in ["public", "member"] {
        for suffix in ["sqlite", "sqlite.gz"] {
            std::fs::write(
                b.catalog.join(format!("{audience}-browser.{suffix}")),
                audience,
            )
            .unwrap();
        }
    }
    b
}

#[tokio::test]
async fn compressed_file_matches_metadata_and_rejects_a_different_generation() {
    let b = fixture();
    let meta = version(Err(StatusCode::UNAUTHORIZED), Extension(b.clone()))
        .await
        .unwrap()
        .0;
    assert_eq!(meta["audience"], "public");
    assert_eq!(meta["gzip_bytes"], 6);
    assert_eq!(
        meta["gzip_hash"],
        format!("{:x}", Sha256::digest(b"public"))
    );
    let app = axum::Router::new()
        .route("/", axum::routing::get(gzip_binary))
        .layer(Extension(b.clone()));
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/?hash={}", meta["gzip_hash"].as_str().unwrap()))
                .header(header::COOKIE, "session=member")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/gzip");
    assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap(),
        "public"
    );
    let changed = app
        .oneshot(
            Request::builder()
                .uri("/?hash=old")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(changed.status(), StatusCode::CONFLICT);
    std::fs::remove_dir_all(b.catalog).unwrap();
}

#[tokio::test]
async fn member_metadata_and_compressed_files_require_authorization() {
    let b = fixture();
    for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        assert_eq!(
            member_version(Err(status), Extension(b.clone()))
                .await
                .unwrap_err()
                .0,
            status
        );
        assert_eq!(
            member_gzip_binary(Err(status), Extension(b.clone()), Query(HashMap::new()))
                .await
                .unwrap_err()
                .0,
            status
        );
    }
    let member = || {
        Ok(CurrentUser {
            subject: "test".into(),
            name: "test".into(),
            groups: vec![],
            andrew_id: "test".into(),
        })
    };
    let meta = member_version(member(), Extension(b.clone()))
        .await
        .unwrap()
        .0;
    assert_eq!(meta["audience"], "member");
    let query = HashMap::from([("hash".into(), meta["gzip_hash"].as_str().unwrap().into())]);
    let response = member_gzip_binary(member(), Extension(b.clone()), Query(query))
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "private, no-store"
    );
    assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap(),
        "member"
    );
    std::fs::remove_dir_all(b.catalog).unwrap();
}

#[tokio::test]
async fn public_download_is_cookie_independent_and_revalidates() {
    let b = fixture();
    let app = axum::Router::new()
        .route("/", axum::routing::get(binary))
        .layer(Extension(b.clone()));
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::COOKIE, "session=member")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, no-cache"
    );
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    assert_eq!(response.headers()[header::VARY], "Accept-Encoding");
    let etag = response.headers()[header::ETAG].clone();
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap(),
        "public"
    );
    let cached = app
        .oneshot(
            Request::builder()
                .uri("/")
                .header(
                    header::IF_NONE_MATCH,
                    format!("\"old\", {}", etag.to_str().unwrap()),
                )
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cached.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(cached.headers()[header::ETAG], etag);
    assert!(
        axum::body::to_bytes(cached.into_body(), 1024)
            .await
            .unwrap()
            .is_empty()
    );
    std::fs::remove_dir_all(b.catalog).unwrap();
}

#[tokio::test]
async fn member_cache_policy_survives_guard_and_checks_authorization() {
    let b = fixture();
    let app = axum::Router::new()
        .route(
            "/",
            axum::routing::get(
                |Extension(b): Extension<Backend>, headers: HeaderMap| async move {
                    member_binary(
                        Ok(CurrentUser {
                            subject: "test".into(),
                            name: "test".into(),
                            groups: vec![],
                            andrew_id: "test".into(),
                        }),
                        Extension(b),
                        headers,
                    )
                    .await
                },
            ),
        )
        .layer(axum::middleware::from_fn(guard))
        .layer(Extension(b.clone()));
    let response = app
        .oneshot(
            Request::builder()
                .uri("/")
                .header(header::IF_NONE_MATCH, "*")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "private, no-cache"
    );
    assert!(
        response
            .headers()
            .get_all(header::VARY)
            .iter()
            .any(|h| h == "Cookie")
    );
    for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        let headers = HeaderMap::from_iter([(header::IF_NONE_MATCH, "*".parse().unwrap())]);
        assert_eq!(
            member_binary(Err(status), Extension(b.clone()), headers)
                .await
                .unwrap_err()
                .0,
            status
        );
    }
    std::fs::remove_dir_all(b.catalog).unwrap();
}

#[tokio::test]
async fn release_activation_replaces_etags_without_changing_inflight_snapshots() {
    let old = fixture();
    let new = fixture();
    let previous = binary(Extension(old.clone()), HeaderMap::new())
        .await
        .unwrap();
    let etag = previous.headers()[header::ETAG].clone();
    std::fs::write(new.catalog.join("public-browser.sqlite"), "new release").unwrap();
    let current = std::sync::RwLock::new(old.clone());
    crate::catalog_release::activate(&current, new.catalog.clone()).unwrap();
    let headers = HeaderMap::from_iter([(header::IF_NONE_MATCH, etag.clone())]);
    let active = current.read().unwrap().clone();
    let response = binary(Extension(active), headers.clone()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_ne!(response.headers()[header::ETAG], etag);
    assert_eq!(
        binary(Extension(old.clone()), headers)
            .await
            .unwrap()
            .status(),
        StatusCode::NOT_MODIFIED
    );
    std::fs::remove_dir_all(old.catalog).unwrap();
    std::fs::remove_dir_all(new.catalog).unwrap();
}
