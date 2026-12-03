//! Read-only catalog queries; public/member separation is enforced here.
use super::*;

pub async fn terms(Extension(b): Extension<Backend>) -> ApiResult {
    Ok(Json(json!(rows(
        &b.db(false)?,
        "SELECT payload_json FROM catalog_terms ORDER BY sort_order",
        vec![]
    )?)))
}
pub async fn geneds(Extension(b): Extension<Backend>) -> ApiResult {
    Ok(Json(json!(rows(
        &b.db(false)?,
        "SELECT payload_json FROM catalog_geneds ORDER BY id",
        vec![]
    )?)))
}
pub async fn courses(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let member = audience(&user)?;
    let request = super::search::request(&q, member)?;
    super::search::execute(&b.db(member)?, &request)
}
pub async fn course(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(code): Path<String>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let db = b.db(audience(&user)?)?;
    let r = rows(
        &db,
        "SELECT payload_json FROM catalog_courses WHERE code=? AND term_id=?",
        vec![
            val(&code),
            val(q.get("term").map(String::as_str).unwrap_or("")),
        ],
    )?;
    Ok(Json(r.into_iter().next().ok_or_else(missing)?))
}
pub async fn instructors(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    require(user)?;
    let items = rows(
        &b.db(true)?,
        "SELECT payload_json FROM catalog_instructors WHERE instr(lower(name || ' ' || department),?)>0 ORDER BY name,id",
        vec![val(&q
            .get("search")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_lowercase())],
    )?;
    Ok(Json(json!({"total":items.len(),"items":items})))
}
pub async fn instructor(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
) -> ApiResult {
    require(user)?;
    Ok(Json(
        rows(
            &b.db(true)?,
            "SELECT payload_json FROM catalog_instructors WHERE id=?",
            vec![val(&id)],
        )?
        .into_iter()
        .next()
        .ok_or_else(missing)?,
    ))
}
pub async fn programs(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let items = rows(
        &b.db(audience(&user)?)?,
        "SELECT json_object('id',id,'name',name,'audit_name',json_extract(payload_json,'$.audit_name')) FROM programs WHERE instr(lower(name),?)>0 ORDER BY name,id",
        vec![val(&q
            .get("search")
            .cloned()
            .unwrap_or_default()
            .to_lowercase())],
    )?;
    Ok(Json(json!({"items":items,"total":items.len()})))
}
pub async fn program(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
) -> ApiResult {
    Ok(Json(
        rows(
            &b.db(audience(&user)?)?,
            "SELECT payload_json FROM programs WHERE id=?",
            vec![val(&id)],
        )?
        .into_iter()
        .next()
        .ok_or_else(missing)?,
    ))
}
pub async fn version(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    let member = audience(&user)?;
    let bytes = std::fs::read(b.catalog.join(if member {
        "member-browser.sqlite"
    } else {
        "public-browser.sqlite"
    }))
    .map_err(|_| {
        ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Catalog unavailable".into(),
        )
    })?;
    Ok(Json(
        json!({"hash":format!("{:x}",Sha256::digest(&bytes)),"bytes":bytes.len(),"format":"sqlite","schema_version":1,"audience":if member{"member"}else{"public"}}),
    ))
}
pub async fn binary(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> Result<Response, ApiError> {
    browser_snapshot(&b, audience(&user)?).await
}

pub async fn member_binary(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> Result<Response, ApiError> {
    require(user)?;
    browser_snapshot(&b, true).await
}

async fn browser_snapshot(b: &Backend, member: bool) -> Result<Response, ApiError> {
    let bytes = tokio::fs::read(b.catalog.join(if member {
        "member-browser.sqlite.gz"
    } else {
        "public-browser.sqlite.gz"
    }))
    .await
    .map_err(|_| {
        ApiError(
            StatusCode::SERVICE_UNAVAILABLE,
            "Catalog unavailable".into(),
        )
    })?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/vnd.sqlite3"),
            (header::CONTENT_ENCODING, "gzip"),
        ],
        bytes,
    )
        .into_response())
}
