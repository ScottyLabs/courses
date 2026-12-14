//! Exercise cookies, token validation, Origin checks and private handlers together.
//! Sessions are seeded only in this test module; production has no seed route.
use super::*;
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode},
};
use axum_oidc::openidconnect::{
    IdToken,
    core::{CoreHmacKey, CoreJweContentEncryptionAlgorithm, CoreJwsSigningAlgorithm},
};
use serde_json::{Value, json};
use tower::ServiceExt;

const SECRET: &str = "test-only-secret-for-signed-oidc-sessions";

fn oidc_client() -> OidcClient<GroupClaims> {
    let metadata = serde_json::from_value(json!({
        "issuer":"https://issuer.test", "authorization_endpoint":"https://issuer.test/authorize",
        "token_endpoint":"https://issuer.test/token", "jwks_uri":"https://issuer.test/keys",
        "jwks":{"keys":[]}, "response_types_supported":["code"],
        "subject_types_supported":["public"], "id_token_signing_alg_values_supported":["HS256"]
    }))
    .unwrap();
    OidcClient::builder()
        .with_default_http_client()
        .with_redirect_url("https://courses.test/auth/callback".parse().unwrap())
        .with_client_id(ClientId::new("courses".into()))
        .with_client_secret(ClientSecret::new(SECRET.into()))
        .manual(metadata)
        .unwrap()
        .build()
}

async fn cookie(store: &MemoryStore, subject: &str, expiry: i64, secret: &str) -> String {
    let claims = serde_json::from_value(json!({
        "iss":"https://issuer.test","sub":subject,"aud":"courses",
        "exp":expiry,"iat":chrono::Utc::now().timestamp(),"name":subject,
        "preferred_username":subject,"groups":[]
    }))
    .unwrap();
    let token: IdToken<
        GroupClaims,
        CoreGenderClaim,
        CoreJweContentEncryptionAlgorithm,
        CoreJwsSigningAlgorithm,
    > = IdToken::new(
        claims,
        &CoreHmacKey::new(secret.as_bytes().to_vec()),
        CoreJwsSigningAlgorithm::HmacSha256,
        None,
        None,
    )
    .unwrap();
    let session = Session::new(
        None,
        Arc::new(store.clone()),
        Some(Expiry::OnInactivity(CookieDuration::hours(1))),
    );
    session.insert("axum-oidc", json!({"Authenticated":{
        "authenticated":{"id_token":token.to_string(),"access_token":"test-access-token",
            "user_info":{"issuer":null,"audiences":null,"standard_claims":{"sub":subject},"additional_claims":{"groups":[]}}},
        "refresh_token":null
    }})).await.unwrap();
    session.save().await.unwrap();
    format!("id={}", session.id().unwrap())
}

fn app(b: backend::Backend, store: MemoryStore) -> Router {
    Router::new()
        .route("/auth/status", get(auth::status))
        .route(
            "/api/schedules",
            get(backend::schedules).post(backend::create_schedule),
        )
        .route(
            "/api/schedules/{id}",
            axum::routing::put(backend::save_schedule).delete(backend::delete_schedule),
        )
        .route(
            "/api/schedules/{id}/share",
            axum::routing::post(backend::share).delete(backend::revoke_share),
        )
        .route("/api/shared-schedules/{id}", get(backend::shared))
        .route("/api/profile/friends/search", get(backend::search_friends))
        .route("/api/profile/friend-link", get(backend::friend_link))
        .route("/api/profile/courses", get(backend::saved))
        .route(
            "/api/profile/courses/{code}",
            axum::routing::put(backend::save_course).delete(backend::unsave_course),
        )
        .route(
            "/api/profile/friends",
            get(backend::friends).post(backend::request_friend),
        )
        .route(
            "/api/profile/friends/{id}",
            axum::routing::delete(backend::remove_friend),
        )
        .route(
            "/api/profile/friends/{id}/accept",
            axum::routing::post(backend::accept_friend),
        )
        .route(
            "/api/profile/friend-visibility",
            get(backend::get_friend_visibility).put(backend::friend_visibility),
        )
        .layer(axum::middleware::from_fn(backend::guard))
        .layer(Extension(b))
        .layer(
            ServiceBuilder::new()
                .layer(HandleErrorLayer::new(|e: MiddlewareError| async move {
                    e.into_response()
                }))
                .layer(OidcAuthLayer::<GroupClaims, SessionWrapper>::new(
                    oidc_client(),
                )),
        )
        .layer(
            SessionManagerLayer::new(store)
                .with_secure(true)
                .with_same_site(SameSite::Lax),
        )
}

async fn call(
    app: &Router,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    origin: Option<&str>,
    value: Value,
) -> (StatusCode, Value) {
    let mut req = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        req = req.header("cookie", cookie);
    }
    if let Some(origin) = origin {
        req = req.header("origin", origin);
    }
    let response = app
        .clone()
        .oneshot(
            req.header("content-type", "application/json")
                .body(Body::from(value.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 128 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn validated_http_sessions_isolate_history_and_enforce_mutual_consent() {
    let b = backend::tests::fixture();
    let catalog = rusqlite::Connection::open(b.catalog.join("member.sqlite")).unwrap();
    for term in ["", "S26"] {
        catalog
            .execute(
                "INSERT INTO catalog_courses VALUES(?, '15-122', ?)",
                rusqlite::params![
                    term,
                    json!({"code":"15-122","name":"Imperative Computation","sections":[]})
                        .to_string()
                ],
            )
            .unwrap();
    }
    catalog
        .execute(
            "INSERT INTO catalog_terms VALUES('S26',1,'{\"id\":\"S26\"}')",
            [],
        )
        .unwrap();
    let store = MemoryStore::default();
    let expires = (chrono::Utc::now() + chrono::Duration::hours(1)).timestamp();
    let alice = cookie(&store, "alice", expires, SECRET).await;
    let bob = cookie(&store, "bob", expires, SECRET).await;
    let expired = cookie(&store, "alice", 1, SECRET).await;
    let forged = cookie(&store, "alice", expires, "wrong-signing-key").await;
    let app = app(b.clone(), store);
    let origin = Some("https://courses.test");
    for invalid in [
        None,
        Some("id=untrusted"),
        Some(expired.as_str()),
        Some(forged.as_str()),
    ] {
        assert_eq!(
            call(
                &app,
                "GET",
                "/api/profile/courses",
                invalid,
                None,
                Value::Null
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            call(
                &app,
                "PUT",
                "/api/profile/courses/15-122",
                invalid,
                origin,
                json!({"status":"saved","owner":"alice"})
            )
            .await
            .0,
            StatusCode::UNAUTHORIZED
        );
    }
    for bad_origin in [None, Some("https://attacker.test")] {
        assert_eq!(
            call(
                &app,
                "PUT",
                "/api/profile/courses/15-122",
                Some(&alice),
                bad_origin,
                json!({"status":"saved"})
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
    }
    for invalid_history in [
        json!({"status":"taken"}),
        json!({"status":"taking","term_id":""}),
        json!({"status":"taken","term_id":"bogus"}),
    ] {
        assert_eq!(
            call(
                &app,
                "PUT",
                "/api/profile/courses/15-122",
                Some(&alice),
                origin,
                invalid_history
            )
            .await
            .0,
            StatusCode::BAD_REQUEST
        );
    }
    for body in [
        json!({"status":"saved"}),
        json!({"status":"taken","term_id":"F26"}),
        json!({"status":"taken","term_id":"S26"}),
    ] {
        assert_eq!(
            call(
                &app,
                "PUT",
                "/api/profile/courses/15-122",
                Some(&alice),
                origin,
                body
            )
            .await
            .0,
            StatusCode::OK
        );
    }
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/courses?status=taken",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1
        .as_array()
        .unwrap()
        .len(),
        2
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/courses?status=taken",
            Some(&bob),
            None,
            Value::Null
        )
        .await
        .1,
        json!([])
    );
    assert_eq!(
        call(
            &app,
            "DELETE",
            "/api/profile/courses/15-122?status=taken&term_id=F26",
            Some(&bob),
            origin,
            Value::Null
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/courses?status=taken",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1
        .as_array()
        .unwrap()
        .len(),
        2
    );
    assert_eq!(
        call(
            &app,
            "DELETE",
            "/api/profile/courses/15-122",
            Some(&alice),
            origin,
            Value::Null
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/courses?status=taken",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1
        .as_array()
        .unwrap()
        .len(),
        2
    );
    call(
        &app,
        "GET",
        "/api/profile/friends",
        Some(&bob),
        None,
        Value::Null,
    )
    .await;
    let request = call(
        &app,
        "POST",
        "/api/profile/friends",
        Some(&alice),
        origin,
        json!({"andrew_id":"bob"}),
    )
    .await;
    assert_eq!(request.0, StatusCode::OK);
    let id = request.1["id"].as_str().unwrap();
    let accept = format!("/api/profile/friends/{id}/accept");
    assert_eq!(
        call(&app, "POST", &accept, Some(&alice), origin, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "POST", &accept, Some(&bob), origin, Value::Null)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    call(
        &app,
        "PUT",
        "/api/profile/courses/15-122",
        Some(&bob),
        origin,
        json!({"status":"taking","term_id":"F26"}),
    )
    .await;
    let friend_path = "/api/profile/friends";
    assert_eq!(
        call(&app, "GET", friend_path, Some(&alice), None, Value::Null)
            .await
            .1[0]["shared_courses"],
        json!([])
    );
    call(
        &app,
        "PUT",
        "/api/profile/friend-visibility",
        Some(&alice),
        origin,
        json!({"share_courses":true}),
    )
    .await;
    assert_eq!(
        call(&app, "GET", friend_path, Some(&alice), None, Value::Null)
            .await
            .1[0]["shared_courses"],
        json!([])
    );
    call(
        &app,
        "PUT",
        "/api/profile/friend-visibility",
        Some(&bob),
        origin,
        json!({"share_courses":true}),
    )
    .await;
    assert_eq!(
        call(&app, "GET", friend_path, Some(&alice), None, Value::Null)
            .await
            .1[0]["shared_courses"],
        json!(["15-122"])
    );
    call(
        &app,
        "PUT",
        "/api/profile/friend-visibility",
        Some(&bob),
        origin,
        json!({"share_courses":false}),
    )
    .await;
    assert_eq!(
        call(&app, "GET", friend_path, Some(&alice), None, Value::Null)
            .await
            .1[0]["shared_courses"],
        json!([])
    );
    call(
        &app,
        "DELETE",
        &format!("/api/profile/friends/{id}"),
        Some(&bob),
        origin,
        Value::Null,
    )
    .await;
    assert_eq!(
        call(&app, "GET", friend_path, Some(&alice), None, Value::Null)
            .await
            .1,
        json!([])
    );
    // Missing catalog rows must not erase or hide the private records.
    catalog.execute("DELETE FROM catalog_courses", []).unwrap();
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/courses?status=taken",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1
        .as_array()
        .unwrap()
        .len(),
        2
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[test]
fn login_return_paths_are_local_profile_and_schedule_destinations() {
    assert_eq!(
        login_destination(Some("/profile/friends?invite=token")),
        "/profile/friends?invite=token"
    );
    assert_eq!(
        login_destination(Some("/schedules?id=plan")),
        "/schedules?id=plan"
    );
    for path in [
        "/schedules-other",
        "/schedules?x=\\attacker",
        "//attacker.test",
        "https://attacker.test",
        "/profile/\\attacker",
        "/profile/\r\nLocation: x",
    ] {
        assert_eq!(login_destination(Some(path)), "/");
    }
}

#[tokio::test]
async fn permanent_friend_links_are_stable_and_only_create_requests_after_explicit_submission() {
    let b = backend::tests::fixture();
    let store = MemoryStore::default();
    let expires = (chrono::Utc::now() + chrono::Duration::hours(1)).timestamp();
    let alice = cookie(&store, "alice", expires, SECRET).await;
    let bob = cookie(&store, "bob", expires, SECRET).await;
    let app = app(b.clone(), store);
    let path = "/api/profile/friend-link";
    assert_eq!(
        call(&app, "GET", path, None, None, Value::Null).await.0,
        StatusCode::UNAUTHORIZED
    );
    let first = call(&app, "GET", path, Some(&alice), None, Value::Null).await;
    assert_eq!(first.0, StatusCode::OK);
    assert_eq!(
        first.1["url"],
        "https://courses.test/profile/friends?add=alice"
    );
    assert_eq!(
        call(&app, "GET", path, Some(&alice), None, Value::Null)
            .await
            .1,
        first.1
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/friend-link?andrew_id=bob",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1,
        first.1
    );
    assert_eq!(
        call(&app, "GET", path, Some(&bob), None, Value::Null)
            .await
            .1["url"],
        "https://courses.test/profile/friends?add=bob"
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/friends",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1,
        json!([])
    );
    let pending = call(
        &app,
        "POST",
        "/api/profile/friends",
        Some(&bob),
        Some("https://courses.test"),
        json!({"andrew_id":"alice"}),
    )
    .await;
    assert_eq!(pending.0, StatusCode::OK);
    assert_eq!(pending.1["status"], "outgoing");
    let incoming = call(
        &app,
        "GET",
        "/api/profile/friends",
        Some(&alice),
        None,
        Value::Null,
    )
    .await
    .1;
    assert_eq!(incoming[0]["status"], "incoming");
    assert_eq!(incoming[0]["shared_courses"], json!([]));
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn friend_search_requires_a_session_and_returns_only_bounded_profile_matches() {
    let b = backend::tests::fixture();
    let db = rusqlite::Connection::open(b.catalog.join("users.sqlite")).unwrap();
    for (subject, id, name) in [
        ("alice-sub", "alice", "Alice Smith"),
        ("alice-other", "asmith", "Alice Smith"),
        ("bob-sub", "bobby", "Robert Jones"),
        ("carla-sub", "carla", "Carla Brown"),
        ("etash-sub", "etashj", "Etash Jhanji"),
    ] {
        db.execute(
            "INSERT INTO profiles(subject,andrew_id,name) VALUES(?,?,?)",
            rusqlite::params![subject, id, name],
        )
        .unwrap();
    }
    for i in 0..20 {
        db.execute(
            "INSERT INTO profiles(subject,andrew_id,name) VALUES(?,?,?)",
            rusqlite::params![
                format!("alex-sub-{i}"),
                format!("alex{i}"),
                format!("Alex Person {i}")
            ],
        )
        .unwrap();
    }
    db.execute_batch("INSERT INTO friendships VALUES('f1','p1','owner','alice-sub',1); INSERT INTO friendships VALUES('f2','p2','owner','bob-sub',0); INSERT INTO friendships VALUES('f3','p3','carla-sub','owner',0);").unwrap();
    let store = MemoryStore::default();
    let expiry = (chrono::Utc::now() + chrono::Duration::hours(1)).timestamp();
    let owner = cookie(&store, "owner", expiry, SECRET).await;
    let newcomer = cookie(&store, "newcomer", expiry, SECRET).await;
    let forged = cookie(&store, "owner", expiry, "wrong-key").await;
    let app = app(b.clone(), store);
    let path = "/api/profile/friends/search?q=alice";
    for session in [None, Some(forged.as_str())] {
        assert_eq!(
            call(&app, "GET", path, session, None, Value::Null).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    for query in [
        "etashj",
        "ETASHJ",
        "etash",
        "etasj",
        "jhanji%20etash",
        "etahs%20jhanji",
    ] {
        let result = call(
            &app,
            "GET",
            &format!("/api/profile/friends/search?q={query}"),
            Some(&owner),
            None,
            Value::Null,
        )
        .await;
        assert_eq!(result.0, StatusCode::OK);
        assert_eq!(result.1[0]["andrew_id"], "etashj", "{query}");
        let fields: Vec<_> = result.1[0]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(fields, vec!["andrew_id", "name", "status"]);
    }
    let duplicate_names = call(&app, "GET", path, Some(&owner), None, Value::Null)
        .await
        .1;
    assert_eq!(duplicate_names.as_array().unwrap().len(), 2);
    assert_eq!(duplicate_names[0]["andrew_id"], "alice");
    assert_eq!(duplicate_names[0]["status"], "accepted");
    assert_eq!(duplicate_names[1]["status"], Value::Null);
    for (query, status) in [("bobby", "outgoing"), ("carla", "incoming")] {
        assert_eq!(
            call(
                &app,
                "GET",
                &format!("/api/profile/friends/search?q={query}"),
                Some(&owner),
                None,
                Value::Null
            )
            .await
            .1[0]["status"],
            status
        );
    }
    for query in ["", "a", "owner", "%25", "unrelated"] {
        assert_eq!(
            call(
                &app,
                "GET",
                &format!("/api/profile/friends/search?q={query}"),
                Some(&owner),
                None,
                Value::Null
            )
            .await
            .1,
            json!([])
        );
    }
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/friends/search?q=alex",
            Some(&owner),
            None,
            Value::Null
        )
        .await
        .1
        .as_array()
        .unwrap()
        .len(),
        8
    );
    assert_eq!(
        call(
            &app,
            "GET",
            &format!("/api/profile/friends/search?q={}", "a".repeat(81)),
            Some(&owner),
            None,
            Value::Null
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    // Normal sign-in status registers the validated identity, without a Friends visit.
    assert_eq!(
        call(
            &app,
            "GET",
            "/auth/status",
            Some(&newcomer),
            None,
            Value::Null
        )
        .await
        .1["can_access_member_catalog"],
        true
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/profile/friends/search?q=newcomer",
            Some(&owner),
            None,
            Value::Null
        )
        .await
        .1[0]["andrew_id"],
        "newcomer"
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn schedule_http_workflow_enforces_revisions_ownership_and_revocation() {
    let b = backend::tests::fixture();
    let store = MemoryStore::default();
    let alice = cookie(
        &store,
        "alice",
        chrono::Utc::now().timestamp() + 3600,
        SECRET,
    )
    .await;
    let bob = cookie(&store, "bob", chrono::Utc::now().timestamp() + 3600, SECRET).await;
    let app = app(b.clone(), store);
    let origin = Some("https://courses.test");
    let body = json!({"name":"Fall plan","term_id":"F26"});
    assert_eq!(
        call(&app, "GET", "/api/schedules", None, None, Value::Null)
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/schedules",
            Some(&alice),
            Some("https://other.test"),
            body.clone()
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (status, mut schedule) =
        call(&app, "POST", "/api/schedules", Some(&alice), origin, body).await;
    assert_eq!(status, StatusCode::OK);
    let path = format!("/api/schedules/{}", schedule["id"].as_str().unwrap());
    schedule["items"] = json!([{"course_code":"15-122","section_ids":["s1"]}]);
    assert_eq!(
        call(&app, "PUT", &path, Some(&bob), origin, schedule.clone())
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "PUT", &path, Some(&alice), origin, schedule.clone())
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call(&app, "PUT", &path, Some(&alice), origin, schedule.clone())
            .await
            .0,
        StatusCode::CONFLICT
    );
    let grant_path = format!("{path}/share");
    assert_eq!(
        call(&app, "POST", &grant_path, Some(&bob), origin, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    let (_, grant) = call(&app, "POST", &grant_path, Some(&alice), origin, Value::Null).await;
    let shared_path = format!(
        "/api/shared-schedules/{}",
        grant["share_id"].as_str().unwrap()
    );
    let (status, shared) = call(&app, "GET", &shared_path, None, None, Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(shared["items"], schedule["items"]);
    assert!(shared.get("owner").is_none());
    assert!(shared.get("revision").is_none());
    assert_eq!(
        call(
            &app,
            "DELETE",
            &grant_path,
            Some(&alice),
            origin,
            Value::Null
        )
        .await
        .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, "GET", &shared_path, None, None, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "DELETE", &path, Some(&bob), origin, Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(&app, "DELETE", &path, Some(&alice), origin, Value::Null)
            .await
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/schedules",
            Some(&alice),
            None,
            Value::Null
        )
        .await
        .1,
        json!([])
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
