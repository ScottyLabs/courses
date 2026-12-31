//! SQLite catalog reads and durable, owner-scoped personal records.
use crate::auth::CurrentUser;
use axum::{
    Extension, Json,
    extract::{Path, Query, Request},
    http::{StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rusqlite::{Connection, params, types::Value as SqlValue};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};

pub async fn catalog_snapshot(
    axum::extract::State(current): axum::extract::State<Arc<std::sync::RwLock<Backend>>>,
    mut request: Request,
    next: Next,
) -> Response {
    let backend = current.read().unwrap().clone();
    request.extensions_mut().insert(backend);
    next.run(request).await
}

type ApiResult = Result<Json<Value>, ApiError>;
#[derive(Debug)]
pub struct ApiError(pub(crate) StatusCode, pub(crate) String);
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"message":self.1}))).into_response()
    }
}
impl From<rusqlite::Error> for ApiError {
    fn from(e: rusqlite::Error) -> Self {
        tracing::error!(error=%e,"database operation failed");
        Self(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Database operation failed".into(),
        )
    }
}
fn bad(msg: &str) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}
fn missing() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "Record not found".into())
}
fn require(user: Result<CurrentUser, StatusCode>) -> Result<CurrentUser, ApiError> {
    user.map_err(|s| ApiError(s, "CMU sign-in required".into()))
}
#[derive(Clone)]
pub struct Backend {
    pub catalog: PathBuf,
    users: Arc<Mutex<Connection>>,
    pub origin: String,
    snapshot_ids: Arc<[OnceLock<snapshots::SnapshotIdentity>; 2]>,
}
impl Backend {
    pub fn open(catalog: PathBuf, users: PathBuf, origin: String) -> anyhow::Result<Self> {
        if let Some(parent) = users.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut db = Connection::open(users)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS schedules(id TEXT PRIMARY KEY,owner TEXT NOT NULL,payload TEXT NOT NULL,revision INTEGER NOT NULL DEFAULT 1,share_id TEXT UNIQUE);
CREATE INDEX IF NOT EXISTS schedule_owner ON schedules(owner);
CREATE TABLE IF NOT EXISTS saved_courses(owner TEXT NOT NULL,code TEXT NOT NULL,status TEXT NOT NULL,term_id TEXT NOT NULL DEFAULT '',PRIMARY KEY(owner,code,status,term_id));
CREATE TABLE IF NOT EXISTS final_imports(owner TEXT NOT NULL,term_id TEXT NOT NULL,payload TEXT NOT NULL,PRIMARY KEY(owner,term_id));
CREATE TABLE IF NOT EXISTS profiles(subject TEXT PRIMARY KEY,andrew_id TEXT NOT NULL UNIQUE,name TEXT NOT NULL,share_courses INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS friendships(id TEXT PRIMARY KEY,pair TEXT NOT NULL UNIQUE,requester TEXT NOT NULL,recipient TEXT NOT NULL,accepted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS friend_invites(token TEXT PRIMARY KEY,owner TEXT NOT NULL,expires_at INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS friend_schedule_shares(owner TEXT PRIMARY KEY,schedule_id TEXT NOT NULL UNIQUE REFERENCES schedules(id) ON DELETE CASCADE);
CREATE TABLE IF NOT EXISTS friend_schedule_exclusions(friendship_id TEXT NOT NULL REFERENCES friendships(id) ON DELETE CASCADE,owner TEXT NOT NULL,PRIMARY KEY(friendship_id,owner));
")?;
        let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let legacy: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('degree_plans')) AND NOT EXISTS(SELECT 1 FROM pragma_table_info('degree_plans') WHERE name='id')",
            [], |row| row.get(0),
        )?;
        if legacy {
            tx.execute_batch("ALTER TABLE degree_plans RENAME TO original_degree_plans;")?;
        }
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS degree_plans(
            owner TEXT NOT NULL, id TEXT NOT NULL, payload TEXT NOT NULL, revision INTEGER NOT NULL,
            PRIMARY KEY(owner,id)
        );",
        )?;
        if legacy {
            tx.execute_batch("INSERT INTO degree_plans(owner,id,payload,revision)
                SELECT owner,'original',json_set(payload,'$.id','original','$.name','My plan'),revision
                FROM original_degree_plans;
                DROP TABLE original_degree_plans;")?;
        }
        tx.pragma_update(None, "user_version", 6)?;
        tx.commit()?;
        Ok(Self {
            catalog,
            snapshot_ids: Arc::new([OnceLock::new(), OnceLock::new()]),
            users: Arc::new(Mutex::new(db)),
            origin: origin.trim_end_matches('/').to_owned(),
        })
    }
    pub fn ready(&self) -> Result<(), ApiError> {
        for member in [false, true] {
            let count: i64 =
                self.db(member)?
                    .query_row("SELECT count(*) FROM catalog_terms", [], |r| r.get(0))?;
            if count == 0 {
                return Err(ApiError(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Catalog has no terms".into(),
                ));
            }
        }
        for name in [
            "public-browser.sqlite",
            "member-browser.sqlite",
            "public-browser.sqlite.gz",
            "member-browser.sqlite.gz",
        ] {
            if !self.catalog.join(name).is_file() {
                return Err(ApiError(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Browser catalog is missing".into(),
                ));
            }
        }
        for member in [false, true] {
            snapshots::identity(self, member)?;
        }
        Ok(())
    }
    pub(crate) fn set_catalog(&mut self, path: PathBuf) {
        self.catalog = path;
        self.snapshot_ids = Arc::new([OnceLock::new(), OnceLock::new()]);
    }
    fn db(&self, member: bool) -> Result<Connection, ApiError> {
        Connection::open_with_flags(
            self.catalog.join(if member {
                "member.sqlite"
            } else {
                "public.sqlite"
            }),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(|_| {
            ApiError(
                StatusCode::SERVICE_UNAVAILABLE,
                "Catalog unavailable; run scripts/import_catalog.py".into(),
            )
        })
    }
}
fn rows(db: &Connection, sql: &str, p: Vec<SqlValue>) -> Result<Vec<Value>, ApiError> {
    let mut q = db.prepare(sql)?;
    let records = q.query_map(rusqlite::params_from_iter(p), |r| r.get::<_, String>(0))?;
    records
        .map(|r| {
            let s = r?;
            serde_json::from_str(&s).map_err(|_| {
                ApiError(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Invalid stored record".into(),
                )
            })
        })
        .collect()
}
fn val(s: &str) -> SqlValue {
    SqlValue::Text(s.to_owned())
}
fn audience(user: &Result<CurrentUser, StatusCode>) -> Result<bool, ApiError> {
    match user {
        Ok(_) => Ok(true),
        Err(StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) => Ok(false),
        Err(s) => Err(ApiError(*s, "CMU sign-in required".into())),
    }
}
pub async fn guard(Extension(b): Extension<Backend>, req: Request, next: Next) -> Response {
    if !matches!(
        *req.method(),
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    ) && req
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        != Some(b.origin.as_str())
    {
        return ApiError(
            StatusCode::FORBIDDEN,
            "Request origin does not match APP_URL".into(),
        )
        .into_response();
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .entry(header::CACHE_CONTROL)
        .or_insert("private, no-store".parse().unwrap());
    response
        .headers_mut()
        .append(header::VARY, "Cookie".parse().unwrap());
    response
}

mod catalog;
mod snapshots;
pub use snapshots::{
    binary, gzip_binary, member_binary, member_gzip_binary, member_version, version,
};
mod degree_plan;
mod personal;
pub use degree_plan::*;
mod search;

pub use catalog::*;
use personal::user_db;
pub use personal::*;

#[cfg(test)]
pub(crate) mod tests;

mod finals;
pub use finals::*;

mod friend_search;
mod friends;
pub use friend_search::search_friends;
pub use friends::*;

mod friend_schedules;
pub use friend_schedules::*;
