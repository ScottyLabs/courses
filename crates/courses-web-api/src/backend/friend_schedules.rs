//! Explicit primary schedule sharing with accepted friends and directional exclusions.
use super::*;

fn selection(db: &Connection, owner: &str) -> Result<Value, ApiError> {
    let id = db.query_row(
        "SELECT (SELECT schedule_id FROM friend_schedule_shares WHERE owner=?)",
        [owner],
        |r| r.get::<_, Option<String>>(0),
    )?;
    Ok(json!({"schedule_id":id}))
}

pub async fn schedule_sharing(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    let user = require(user)?;
    Ok(Json(selection(&*user_db(&b)?, &user.subject)?))
}

pub async fn set_schedule_sharing(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
    Json(value): Json<Value>,
) -> ApiResult {
    let user = require(user)?;
    let enabled = value["enabled"]
        .as_bool()
        .ok_or_else(|| bad("enabled must be a boolean"))?;
    let db = user_db(&b)?;
    let owned: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM schedules WHERE id=? AND owner=?)",
        params![id, user.subject],
        |r| r.get(0),
    )?;
    if !owned {
        return Err(missing());
    }
    if enabled {
        db.execute("INSERT INTO friend_schedule_shares(owner,schedule_id) VALUES(?,?) ON CONFLICT(owner) DO UPDATE SET schedule_id=excluded.schedule_id", params![user.subject,id])?;
    } else {
        // A stale tab cannot disable a different schedule selected in another tab.
        db.execute(
            "DELETE FROM friend_schedule_shares WHERE owner=? AND schedule_id=?",
            params![user.subject, id],
        )?;
    }
    Ok(Json(selection(&db, &user.subject)?))
}

pub async fn friend_schedule_visibility(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
    Json(value): Json<Value>,
) -> ApiResult {
    let user = require(user)?;
    let hidden = value["hidden"]
        .as_bool()
        .ok_or_else(|| bad("hidden must be a boolean"))?;
    let db = user_db(&b)?;
    let accepted: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM friendships WHERE id=? AND accepted=1 AND (requester=? OR recipient=?))", params![id,user.subject,user.subject], |r| r.get(0))?;
    if !accepted {
        return Err(missing());
    }
    if hidden {
        db.execute(
            "INSERT OR IGNORE INTO friend_schedule_exclusions(friendship_id,owner) VALUES(?,?)",
            params![id, user.subject],
        )?;
    } else {
        db.execute(
            "DELETE FROM friend_schedule_exclusions WHERE friendship_id=? AND owner=?",
            params![id, user.subject],
        )?;
    }
    Ok(Json(json!({"hidden":hidden})))
}

pub async fn friend_schedules(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(query): Query<HashMap<String, String>>,
) -> ApiResult {
    let user = require(user)?;
    let term = query
        .get("term")
        .filter(|t| !t.is_empty())
        .ok_or_else(|| bad("Term required"))?;
    let db = user_db(&b)?;
    let list = rows(
        &db,
        "SELECT json_object('friend_id',f.id,'name',p.name,'items',json_extract(s.payload,'$.items')) FROM friendships f JOIN profiles p ON p.subject=CASE WHEN f.requester=? THEN f.recipient ELSE f.requester END JOIN friend_schedule_shares g ON g.owner=p.subject JOIN schedules s ON s.id=g.schedule_id AND s.owner=g.owner WHERE f.accepted=1 AND (f.requester=? OR f.recipient=?) AND json_extract(s.payload,'$.term_id')=? AND NOT EXISTS(SELECT 1 FROM friend_schedule_exclusions x WHERE x.friendship_id=f.id AND x.owner=p.subject) ORDER BY p.name COLLATE NOCASE,f.id",
        vec![
            val(&user.subject),
            val(&user.subject),
            val(&user.subject),
            val(term),
        ],
    )?;
    Ok(Json(json!(list)))
}
