use super::*;
pub(crate) fn fixture() -> Backend {
    let root = std::env::temp_dir().join(format!("courses-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    for audience in ["public", "member"] {
        let db = Connection::open(root.join(format!("{audience}.sqlite"))).unwrap();
        db.execute_batch("CREATE TABLE catalog_terms(id TEXT,sort_order INTEGER,payload_json TEXT); INSERT INTO catalog_terms VALUES('F26',0,'{}'); CREATE TABLE catalog_courses(term_id TEXT,code TEXT,payload_json TEXT); CREATE TABLE catalog_instructors(id TEXT,name TEXT,department TEXT,payload_json TEXT); CREATE TABLE catalog_geneds(id TEXT,payload_json TEXT);").unwrap();
        db.execute(
            "INSERT INTO catalog_courses VALUES('F26','15-122',?)",
            [json!({"code":"15-122","sections":[{"id":"s1"}]}).to_string()],
        )
        .unwrap();
    }
    Backend::open(
        root.clone(),
        root.join("users.sqlite"),
        "https://courses.test".into(),
    )
    .unwrap()
}
fn user(id: &str) -> Result<CurrentUser, StatusCode> {
    Ok(CurrentUser {
        subject: id.into(),
        name: id.into(),
        groups: vec![],
        andrew_id: id.into(),
    })
}
fn body() -> Value {
    json!({"name":"Fall plan","term_id":"F26"})
}

#[test]
fn existing_degree_plan_keeps_its_data_and_revision_across_restarts() {
    let root = std::env::temp_dir().join(format!("courses-upgrade-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("users.db");
    let old = Connection::open(&path).unwrap();
    old.execute_batch("CREATE TABLE degree_plans(owner TEXT PRIMARY KEY, payload TEXT NOT NULL, revision INTEGER NOT NULL); PRAGMA user_version=5;").unwrap();
    let original = json!({"revision":7,"start":2025,"courses":[{"term":"F25","code":"15-112"}],"programs":["3:4"],"goals":[],"units":360});
    old.execute(
        "INSERT INTO degree_plans VALUES(?,?,7)",
        params!["alice", original.to_string()],
    )
    .unwrap();
    drop(old);
    for _ in 0..2 {
        let b = Backend::open(root.clone(), path.clone(), "https://courses.test".into()).unwrap();
        let db = user_db(&b).unwrap();
        let mut expected = original.clone();
        expected["name"] = json!("My plan");
        expected["id"] = json!("original");
        assert_eq!(
            rows(
                &db,
                "SELECT payload FROM degree_plans WHERE owner='alice' AND revision=7",
                vec![]
            )
            .unwrap(),
            vec![expected]
        );
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn v3_private_database_upgrade_preserves_records_and_defaults_to_no_schedule_sharing() {
    let root = std::env::temp_dir().join(format!("courses-migration-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).unwrap();
    let path = root.join("users.sqlite");
    let old = Connection::open(&path).unwrap();
    // The schema shipped before friend schedule sharing, with isolated fixture records.
    old.execute_batch(
        r#"CREATE TABLE schedules(id TEXT PRIMARY KEY,owner TEXT NOT NULL,payload TEXT NOT NULL,revision INTEGER NOT NULL DEFAULT 1,share_id TEXT UNIQUE);
CREATE INDEX schedule_owner ON schedules(owner);
CREATE TABLE saved_courses(owner TEXT NOT NULL,code TEXT NOT NULL,status TEXT NOT NULL,term_id TEXT NOT NULL DEFAULT '',PRIMARY KEY(owner,code,status,term_id));
CREATE TABLE final_imports(owner TEXT NOT NULL,term_id TEXT NOT NULL,payload TEXT NOT NULL,PRIMARY KEY(owner,term_id));
CREATE TABLE profiles(subject TEXT PRIMARY KEY,andrew_id TEXT NOT NULL UNIQUE,name TEXT NOT NULL,share_courses INTEGER NOT NULL DEFAULT 0);
CREATE TABLE friendships(id TEXT PRIMARY KEY,pair TEXT NOT NULL UNIQUE,requester TEXT NOT NULL,recipient TEXT NOT NULL,accepted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE friend_invites(token TEXT PRIMARY KEY,owner TEXT NOT NULL,expires_at INTEGER NOT NULL);
INSERT INTO schedules VALUES('plan','alice','{"name":"Fall plan","term_id":"F26","items":[]}',7,'existing-token');
INSERT INTO saved_courses VALUES('alice','15-122','saved',''),('alice','15-122','taken','F25'),('alice','15-122','taken','F26');
INSERT INTO final_imports VALUES('alice','S26','{"fixture":true}');
INSERT INTO profiles VALUES('alice','alice','Alice',1),('bob','bob','Bob',1);
INSERT INTO friendships VALUES('friends','alice:bob','alice','bob',1);
INSERT INTO friend_invites VALUES('existing-invite','alice',2000000000);
PRAGMA user_version=3;"#,
    )
    .unwrap();
    let tables = [
        "schedules",
        "saved_courses",
        "final_imports",
        "profiles",
        "friendships",
        "friend_invites",
    ];
    let snapshot = |db: &Connection| -> Vec<Vec<Vec<SqlValue>>> {
        tables
            .iter()
            .map(|table| {
                let mut statement = db
                    .prepare(&format!("SELECT * FROM {table} ORDER BY rowid"))
                    .unwrap();
                let columns = statement.column_count();
                statement
                    .query_map([], |row| (0..columns).map(|i| row.get(i)).collect())
                    .unwrap()
                    .collect::<Result<Vec<_>, _>>()
                    .unwrap()
            })
            .collect()
    };
    let before = snapshot(&old);
    drop(old);
    for _ in 0..2 {
        let backend =
            Backend::open(root.clone(), path.clone(), "https://courses.test".into()).unwrap();
        let db = user_db(&backend).unwrap();
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            6
        );
        assert_eq!(snapshot(&db), before);
        assert_eq!(
            db.query_row("SELECT count(*) FROM friend_schedule_shares", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM friend_schedule_exclusions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        // New relations work with existing records, including foreign-key cleanup.
        db.execute("SAVEPOINT sharing_test", []).unwrap();
        db.execute(
            "INSERT INTO friend_schedule_shares VALUES('alice','plan')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO friend_schedule_exclusions VALUES('friends','alice')",
            [],
        )
        .unwrap();
        db.execute("DELETE FROM schedules WHERE id='plan'", [])
            .unwrap();
        db.execute("DELETE FROM friendships WHERE id='friends'", [])
            .unwrap();
        assert_eq!(
            db.query_row("SELECT count(*) FROM friend_schedule_shares", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM friend_schedule_exclusions", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        db.execute_batch("ROLLBACK TO sharing_test; RELEASE sharing_test;")
            .unwrap();
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn requests_capture_one_catalog_generation_across_refresh() {
    use tower::ServiceExt;
    let old = fixture();
    let new = fixture();
    let state = Arc::new(std::sync::RwLock::new(old.clone()));
    let (entered_tx, entered_rx) = tokio::sync::oneshot::channel();
    let entered = Arc::new(Mutex::new(Some(entered_tx)));
    let resume = Arc::new(tokio::sync::Notify::new());
    let router = axum::Router::new()
        .route(
            "/",
            axum::routing::get({
                let resume = resume.clone();
                move |Extension(snapshot): Extension<Backend>| {
                    let entered = entered.clone();
                    let resume = resume.clone();
                    async move {
                        let first = entered.lock().unwrap().take();
                        if let Some(tx) = first {
                            tx.send(()).unwrap();
                            resume.notified().await;
                        }
                        snapshot.catalog.display().to_string()
                    }
                }
            }),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            catalog_snapshot,
        ));
    let pending = tokio::spawn(
        router.clone().oneshot(
            axum::http::Request::builder()
                .uri("/")
                .body(axum::body::Body::empty())
                .unwrap(),
        ),
    );
    entered_rx.await.unwrap();
    // Replacing the shared generation must not change the in-flight snapshot.
    // A broken release cannot replace the currently served generation.
    assert!(crate::catalog_release::activate(&state, new.catalog.join("missing")).is_err());
    assert_eq!(state.read().unwrap().catalog, old.catalog);
    for name in [
        "public-browser.sqlite",
        "member-browser.sqlite",
        "public-browser.sqlite.gz",
        "member-browser.sqlite.gz",
    ] {
        std::fs::write(new.catalog.join(name), b"browser catalog").unwrap();
    }
    assert!(crate::catalog_release::activate(&state, new.catalog.clone()).unwrap());
    assert!(Arc::ptr_eq(&state.read().unwrap().users, &old.users));
    resume.notify_one();
    let response = pending.await.unwrap().unwrap();
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap(),
        old.catalog.display().to_string()
    );
    let response = router
        .oneshot(
            axum::http::Request::builder()
                .uri("/")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap(),
        new.catalog.display().to_string()
    );
}
#[tokio::test]
async fn personal_records_survive_restart_and_enforce_ownership() {
    let b = fixture();
    let created = create_schedule(user("alice"), Extension(b.clone()), Json(body()))
        .await
        .unwrap()
        .0;
    let id = created["id"].as_str().unwrap().to_owned();
    assert_eq!(
        delete_schedule(user("bob"), Extension(b.clone()), Path(id.clone()))
            .await
            .unwrap_err()
            .0,
        StatusCode::NOT_FOUND
    );
    let reopened = Backend::open(
        b.catalog.clone(),
        b.catalog.join("users.sqlite"),
        b.origin.clone(),
    )
    .unwrap();
    assert_eq!(
        schedules(user("alice"), Extension(reopened))
            .await
            .unwrap()
            .0
            .as_array()
            .unwrap()
            .len(),
        1
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
#[tokio::test]
async fn saved_courses_survive_restart_and_are_owner_scoped() {
    let b = fixture();
    let catalog = Connection::open(b.catalog.join("member.sqlite")).unwrap();
    catalog
        .execute(
            "INSERT INTO catalog_courses VALUES('', '15-122', ?)",
            [json!({"code":"15-122","sections":[]}).to_string()],
        )
        .unwrap();
    let _ = save_course(
        user("alice"),
        Extension(b.clone()),
        Path("15-122".into()),
        Json(json!({"status":"saved"})),
    )
    .await
    .unwrap();
    let _ = save_course(
        user("alice"),
        Extension(b.clone()),
        Path("15-122".into()),
        Json(json!({"status":"taken","term_id":"F26"})),
    )
    .await
    .unwrap();
    let reopened = Backend::open(
        b.catalog.clone(),
        b.catalog.join("users.sqlite"),
        b.origin.clone(),
    )
    .unwrap();
    assert_eq!(
        saved(
            user("alice"),
            Extension(reopened.clone()),
            Query(HashMap::new())
        )
        .await
        .unwrap()
        .0
        .as_array()
        .unwrap()
        .len(),
        1
    );
    assert!(
        saved(
            user("bob"),
            Extension(reopened.clone()),
            Query(HashMap::new())
        )
        .await
        .unwrap()
        .0
        .as_array()
        .unwrap()
        .is_empty()
    );
    unsave_course(
        user("alice"),
        Extension(reopened.clone()),
        Path("15-122".into()),
        Query(HashMap::new()),
    )
    .await
    .unwrap();
    assert!(
        saved(
            user("alice"),
            Extension(reopened.clone()),
            Query(HashMap::new())
        )
        .await
        .unwrap()
        .0
        .as_array()
        .unwrap()
        .is_empty()
    );
    assert_eq!(
        saved(
            user("alice"),
            Extension(reopened),
            Query(HashMap::from([("status".into(), "taken".into())]))
        )
        .await
        .unwrap()
        .0
        .as_array()
        .unwrap()
        .len(),
        1
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
#[tokio::test]
async fn stale_revisions_and_wrong_sections_are_rejected() {
    let b = fixture();
    let mut v = create_schedule(user("alice"), Extension(b.clone()), Json(body()))
        .await
        .unwrap()
        .0;
    let id = v["id"].as_str().unwrap().to_owned();
    v["items"] = json!([{"course_code":"15-122","section_ids":["s1"]}]);
    let _ = save_schedule(
        user("alice"),
        Extension(b.clone()),
        Path(id.clone()),
        Json(v.clone()),
    )
    .await
    .unwrap();
    assert_eq!(
        save_schedule(
            user("alice"),
            Extension(b.clone()),
            Path(id.clone()),
            Json(v.clone())
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::CONFLICT
    );
    v["items"][0]["section_ids"] = json!(["other-course"]);
    assert_eq!(
        save_schedule(user("alice"), Extension(b.clone()), Path(id), Json(v))
            .await
            .unwrap_err()
            .0,
        StatusCode::BAD_REQUEST
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
#[tokio::test]
async fn shares_can_be_revoked_and_exclude_owner() {
    let b = fixture();
    let v = create_schedule(user("alice"), Extension(b.clone()), Json(body()))
        .await
        .unwrap()
        .0;
    let id = v["id"].as_str().unwrap().to_owned();
    let grant = share(user("alice"), Extension(b.clone()), Path(id.clone()))
        .await
        .unwrap()
        .0;
    let token = grant["share_id"].as_str().unwrap().to_owned();
    let view = shared(Extension(b.clone()), Path(token.clone()))
        .await
        .unwrap()
        .0;
    assert!(view.get("owner").is_none());
    assert_eq!(view["id"], "shared");
    revoke_share(user("alice"), Extension(b.clone()), Path(id))
        .await
        .unwrap();
    assert_eq!(
        shared(Extension(b.clone()), Path(token))
            .await
            .unwrap_err()
            .0,
        StatusCode::NOT_FOUND
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
#[tokio::test]
async fn anonymous_cannot_read_instructors_or_personal_data() {
    let b = fixture();
    assert!(!audience(&Err(StatusCode::FORBIDDEN)).unwrap());
    assert_eq!(
        instructors(
            Err(StatusCode::UNAUTHORIZED),
            Extension(b.clone()),
            Query(HashMap::new())
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        schedules(Err(StatusCode::FORBIDDEN), Extension(b.clone()))
            .await
            .unwrap_err()
            .0,
        StatusCode::FORBIDDEN
    );
    assert!(search::request(&HashMap::from([("min_fce".into(), "4".into())]), false).is_err());
    std::fs::remove_dir_all(&b.catalog).unwrap();
}
#[tokio::test]
async fn member_snapshot_requires_access_even_when_cached() {
    let b = fixture();
    std::fs::write(b.catalog.join("public-browser.sqlite.gz"), b"public").unwrap();
    std::fs::write(b.catalog.join("member-browser.sqlite.gz"), b"member").unwrap();

    for audience in ["public", "member"] {
        std::fs::write(
            b.catalog.join(format!("{audience}-browser.sqlite")),
            audience,
        )
        .unwrap();
    }
    for status in [StatusCode::UNAUTHORIZED, StatusCode::FORBIDDEN] {
        assert_eq!(
            member_binary(
                Err(status),
                Extension(b.clone()),
                axum::http::HeaderMap::from_iter([(header::IF_NONE_MATCH, "*".parse().unwrap())])
            )
            .await
            .unwrap_err()
            .0,
            status
        );
        let response = binary(Extension(b.clone()), axum::http::HeaderMap::new())
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(&body[..], b"public");
    }

    let response = member_binary(
        user("alice"),
        Extension(b.clone()),
        axum::http::HeaderMap::new(),
    )
    .await
    .unwrap();
    let body = axum::body::to_bytes(response.into_body(), 1024)
        .await
        .unwrap();
    assert_eq!(&body[..], b"member");
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn origin_is_required_for_cookie_mutations() {
    use tower::ServiceExt;
    let b = fixture();
    let app = axum::Router::new()
        .route("/write", axum::routing::post(|| async { "ok" }))
        .layer(axum::middleware::from_fn(guard))
        .layer(Extension(b.clone()));
    for origin in [
        None,
        Some("https://evil.test"),
        Some("https://courses.test"),
    ] {
        let mut req = Request::builder().method("POST").uri("/write");
        if let Some(origin) = origin {
            req = req.header(header::ORIGIN, origin)
        }
        let result = app
            .clone()
            .oneshot(req.body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(
            result.status(),
            if origin == Some("https://courses.test") {
                StatusCode::OK
            } else {
                StatusCode::FORBIDDEN
            }
        );
    }
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn friendship_requires_consent_and_invites_are_single_use() {
    let b = fixture();
    register_user(&b, &user("alice").unwrap()).unwrap();
    register_user(&b, &user("bob").unwrap()).unwrap();
    let request = request_friend(
        user("alice"),
        Extension(b.clone()),
        Json(json!({"andrew_id":"bob"})),
    )
    .await
    .unwrap()
    .0;
    let id = request["id"].as_str().unwrap().to_owned();
    assert_eq!(
        accept_friend(user("alice"), Extension(b.clone()), Path(id.clone()))
            .await
            .unwrap_err()
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        friends(user("bob"), Extension(b.clone())).await.unwrap().0[0]["status"],
        "incoming"
    );
    accept_friend(user("bob"), Extension(b.clone()), Path(id.clone()))
        .await
        .unwrap();
    assert_eq!(
        friends(user("alice"), Extension(b.clone()))
            .await
            .unwrap()
            .0[0]["status"],
        "accepted"
    );
    assert_eq!(
        friends(user("alice"), Extension(b.clone()))
            .await
            .unwrap()
            .0[0]["shared_courses"],
        json!([])
    );
    remove_friend(user("bob"), Extension(b.clone()), Path(id))
        .await
        .unwrap();
    let link = invite(user("alice"), Extension(b.clone())).await.unwrap().0;
    let token = link["id"].as_str().unwrap().to_owned();
    redeem_invite(user("bob"), Extension(b.clone()), Path(token.clone()))
        .await
        .unwrap();
    assert_eq!(
        redeem_invite(user("bob"), Extension(b.clone()), Path(token))
            .await
            .unwrap_err()
            .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        friends(user("bob"), Extension(b.clone())).await.unwrap().0[0]["status"],
        "accepted"
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn finals_are_private_and_deleting_another_users_import_is_impossible() {
    let b = fixture();
    user_db(&b)
        .unwrap()
        .execute(
            "INSERT INTO final_imports VALUES('alice','F26','[{\"course_code\":\"15-122\"}]')",
            [],
        )
        .unwrap();
    let query = || Query(HashMap::from([("term".into(), "F26".into())]));
    assert_eq!(
        finals(Err(StatusCode::UNAUTHORIZED), Extension(b.clone()), query())
            .await
            .unwrap_err()
            .0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        finals(user("bob"), Extension(b.clone()), query())
            .await
            .unwrap()
            .0,
        json!([])
    );
    clear_finals(user("bob"), Extension(b.clone()), query())
        .await
        .unwrap();
    let reopened = Backend::open(
        b.catalog.clone(),
        b.catalog.join("users.sqlite"),
        b.origin.clone(),
    )
    .unwrap();
    assert_eq!(
        finals(user("alice"), Extension(reopened), query())
            .await
            .unwrap()
            .0
            .as_array()
            .unwrap()
            .len(),
        1
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn instructor_history_is_member_only_and_directory_omits_placeholder_and_inactive_entries() {
    let b = fixture();
    let db = Connection::open(b.catalog.join("member.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE catalog_instructor_fces(instructor_id TEXT,term_id TEXT,course_code TEXT,payload_json TEXT);").unwrap();
    for (id, name, activity, available) in [
        ("one", "Ada", 80, true),
        ("blank", "[] []", 90, true),
        ("inactive", "Former", 0, false),
    ] {
        db.execute("INSERT INTO catalog_instructors VALUES(?,?,NULL,?)", params![id,name,json!({"id":id,"name":name,"activity_order":activity,"has_activity":available,"fce_history_version":1}).to_string()]).unwrap();
    }
    db.execute("INSERT INTO catalog_instructor_fces VALUES('one','F10','15-100',?)", [json!({"term_id":"F10","course_code":"15-100","overall_teaching":4.5,"weights":{"overall_teaching":4}}).to_string()]).unwrap();
    drop(db);
    let listed = instructors(user("alice"), Extension(b.clone()), Query(HashMap::new()))
        .await
        .unwrap()
        .0;
    assert_eq!(listed["total"], 1);
    assert_eq!(listed["items"][0]["id"], "one");
    let detail = instructor(user("alice"), Extension(b.clone()), Path("one".into()))
        .await
        .unwrap()
        .0;
    assert_eq!(detail["fce_history"][0]["term_id"], "F10");
    assert_eq!(detail["fce_history"][0]["overall_teaching"], 4.5);
    assert_eq!(
        instructor(
            Err(StatusCode::UNAUTHORIZED),
            Extension(b.clone()),
            Path("one".into())
        )
        .await
        .unwrap_err()
        .0,
        StatusCode::UNAUTHORIZED
    );
    std::fs::remove_dir_all(&b.catalog).unwrap();
}

#[tokio::test]
async fn complete_course_fces_require_membership_and_preserve_sections_and_old_terms() {
    let b = fixture();
    let db = Connection::open(b.catalog.join("member.sqlite")).unwrap();
    db.execute_batch("CREATE TABLE catalog_fces(source_row INTEGER,course_code TEXT,term_id TEXT,section TEXT,instructor TEXT,payload_json TEXT);").unwrap();
    for (index, code, term, instructor) in [
        (1, "15-122", "F10", "Ada"),
        (2, "15-122", "S26", "Grace"),
        (3, "21-127", "S26", "Other"),
    ] {
        db.execute("INSERT INTO catalog_fces VALUES(?,?,?,'A',?,?)", rusqlite::params![index,code,term,instructor,json!({"source_row":index,"course_code":code,"term_id":term,"instructor":instructor,"section":"A","clarity":4.5}).to_string()]).unwrap();
    }
    drop(db);
    assert!(
        course_fces(
            Err(StatusCode::UNAUTHORIZED),
            Extension(b.clone()),
            Path("15-122".into())
        )
        .await
        .is_err()
    );
    let Json(result) = course_fces(user("member"), Extension(b.clone()), Path("15-122".into()))
        .await
        .unwrap();
    let rows = result.as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["term_id"], "F10");
    assert_eq!(rows[0]["clarity"], 4.5);
    assert_eq!(rows[1]["instructor"], "Grace");
    let Json(result) = course_fces(
        user("member"),
        Extension(b),
        Path("15-122' OR 1=1--".into()),
    )
    .await
    .unwrap();
    assert!(result.as_array().unwrap().is_empty());
}
