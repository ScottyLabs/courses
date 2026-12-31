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
    let mut payload = r.into_iter().next().ok_or_else(missing)?;
    payload["geneds"] = json!(rows(
        &db,
        "SELECT payload_json FROM catalog_geneds WHERE id IN (SELECT value FROM json_each(?, '$.gened_tags')) ORDER BY id",
        vec![val(&payload.to_string())],
    )?);
    Ok(Json(payload))
}
pub async fn instructors(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    require(user)?;
    let items = rows(
        &b.db(true)?,
        "SELECT payload_json FROM catalog_instructors WHERE trim(replace(coalesce(name,''),'[]',''))<>'' AND lower(trim(name)) NOT IN ('none','null','n/a','tba','tbd','staff','unknown','instructor') AND coalesce(json_extract(payload_json,'$.has_activity'),1)=1 AND instr(lower(id || ' ' || name || ' ' || coalesce(department,'')),?)>0 ORDER BY coalesce(json_extract(payload_json,'$.activity_order'),0) DESC,name COLLATE NOCASE,id",
        vec![val(&q
            .get("search")
            .cloned()
            .unwrap_or_default()
            .trim()
            .to_lowercase())],
    )?;
    Ok(Json(json!({"total":items.len(),"items":items})))
}
/// Complete section-level observations are served only from the authenticated member catalog.
pub async fn course_fces(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(code): Path<String>,
) -> ApiResult {
    require(user)?;
    Ok(Json(json!(rows(
        &b.db(true)?,
        "SELECT payload_json FROM catalog_fces WHERE course_code=? ORDER BY term_id,section,instructor,source_row",
        vec![val(&code)],
    )?)))
}
pub async fn instructor(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
) -> ApiResult {
    require(user)?;
    let db = b.db(true)?;
    let mut payload = rows(
        &db,
        "SELECT payload_json FROM catalog_instructors WHERE id=?",
        vec![val(&id)],
    )?
    .into_iter()
    .next()
    .ok_or_else(missing)?;
    if payload["fce_history_version"] == 1 {
        payload["fce_history"] = json!(rows(
            &db,
            "SELECT payload_json FROM catalog_instructor_fces WHERE instructor_id=? ORDER BY term_id,course_code",
            vec![val(&id)]
        )?);
    }
    Ok(Json(payload))
}
pub async fn programs(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Query(q): Query<HashMap<String, String>>,
) -> ApiResult {
    let items = rows(
        &b.db(audience(&user)?)?,
        "SELECT json_object('id',id,'name',name,'audit_name',json_extract(payload_json,'$.audit_name'),'root_name',json_extract(payload_json,'$.tree.screen_name'),'program_type',json_extract(payload_json,'$.program_type')) FROM programs WHERE instr(lower(name),?)>0 ORDER BY name,id",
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
