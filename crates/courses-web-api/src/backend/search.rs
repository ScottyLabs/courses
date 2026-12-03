//! Validate the HTTP request, then use the exact SQL used by SQLite WASM.
use super::*;

const QUERY: &str = include_str!("../../../../sites/web/src/lib/sql/course-search.sql");
const FCE_INDEX: &str = include_str!("../../../../sites/web/src/lib/sql/fce-compat.sql");
const INDEX: &str = include_str!("../../../../sites/web/src/lib/sql/search-index.sql");

pub(super) fn request(q: &HashMap<String, String>, member: bool) -> Result<Value, ApiError> {
    let get = |key: &str| q.get(key).map(String::as_str).unwrap_or("");
    let search = get("search").trim().to_lowercase();
    if search.chars().count() > 256 {
        return Err(bad("Search must be at most 256 characters"));
    }
    let compact: String = search
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let tokens: Vec<_> = if !compact.is_empty() && compact.chars().all(|c| c.is_ascii_digit()) {
        vec![compact.as_str()]
    } else {
        search
            .split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .collect()
    };
    if tokens.len() > 16 {
        return Err(bad("Use at most 16 search words"));
    }
    let expression = if tokens.is_empty() {
        "\"\"".into()
    } else {
        tokens
            .iter()
            .map(|s| format!("\"{s}\"*"))
            .collect::<Vec<_>>()
            .join(" AND ")
    };
    let sort = q.get("sort").map(String::as_str).unwrap_or("relevance");
    if ![
        "relevance",
        "course-id",
        "course-name",
        "units-asc",
        "units-desc",
        "fce-asc",
        "fce-desc",
        "hours-asc",
        "hours-desc",
    ]
    .contains(&sort)
    {
        return Err(bad("Unknown search sort"));
    }
    if !member
        && (!get("min_fce").is_empty()
            || !get("max_fce").is_empty()
            || sort.starts_with("fce-")
            || sort.starts_with("hours-"))
    {
        return Err(ApiError(
            StatusCode::UNAUTHORIZED,
            "FCE filters and sorting require CMU sign-in".into(),
        ));
    }
    let number = |key: &str, min: f64, max: f64| -> Result<Option<f64>, ApiError> {
        if get(key).is_empty() {
            return Ok(None);
        }
        let n = get(key)
            .parse::<f64>()
            .map_err(|_| bad("Invalid numeric filter"))?;
        if !n.is_finite() || n < min || n > max {
            return Err(bad("Invalid filter range"));
        }
        Ok(Some(n))
    };
    let units = number("units", 0., 1000.)?;
    let min_units = number("min_units", 0., 1000.)?.or(units);
    let max_units = number("max_units", 0., 1000.)?.or(units);
    let min_fce = number("min_fce", 0., 5.)?;
    let max_fce = number("max_fce", 0., 5.)?;
    if matches!((min_units, max_units), (Some(a), Some(b)) if a > b)
        || matches!((min_fce, max_fce), (Some(a), Some(b)) if a > b)
    {
        return Err(bad("Minimum must not exceed maximum"));
    }
    let level = number("level", 0., 900.)?;
    if level.is_some_and(|n| n % 100. != 0.) {
        return Err(bad("Invalid course level"));
    }
    let season = get("offered_in");
    if !season.is_empty() && !["fall", "spring", "summer"].contains(&season) {
        return Err(bad("Invalid season"));
    }
    let semesters = q.get("fce_semesters").map(String::as_str).unwrap_or("4");
    let semesters = match semesters {
        "2" => 2,
        "4" => 4,
        "6" => 6,
        "all" => 0,
        _ => return Err(bad("Invalid FCE window")),
    };
    let seasons = q.get("fce_seasons").map(String::as_str).unwrap_or("SMF");
    let season_values: Vec<_> = seasons.chars().map(|c| c.to_string()).collect();
    if seasons.chars().any(|c| !"SMF".contains(c))
        || season_values
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != season_values.len()
    {
        return Err(bad("Invalid FCE seasons"));
    }
    let integer = |key: &str, default: i64, max: i64| -> Result<i64, ApiError> {
        let n = q
            .get(key)
            .map(|s| s.parse::<i64>())
            .transpose()
            .map_err(|_| bad("Invalid search page"))?
            .unwrap_or(default);
        if n < 1 || n > max {
            return Err(bad("Invalid search page"));
        }
        Ok(n)
    };
    let codes = q.get("codes").map(|text| {
        if text.is_empty() {
            vec![]
        } else {
            text.split(',').map(String::from).collect::<Vec<_>>()
        }
    });
    if codes.as_ref().is_some_and(|codes| {
        codes.len() > 10000
            || codes.iter().any(|code| {
                let b = code.as_bytes();
                b.len() != 6
                    || b[2] != b'-'
                    || b.iter()
                        .enumerate()
                        .any(|(i, c)| i != 2 && !c.is_ascii_digit())
            })
    }) {
        return Err(bad("Invalid saved course codes"));
    }
    let optional = |s: &str| if s.is_empty() { Value::Null } else { json!(s) };
    Ok(json!({
        "search": search, "compact": compact, "match": expression, "sort": sort, "member": member,
        "term": get("term"), "codes": codes, "department": optional(get("department")),
        "level": level, "offered_in": optional(season), "min_units": min_units, "max_units": max_units,
        "min_fce": min_fce, "max_fce": max_fce, "gened": optional(get("gened")),
        "fce_semesters": semesters, "fce_seasons": season_values,
        "fce_season_mask": seasons.chars().fold(0, |mask,c| mask | match c { 'S' => 1, 'M' => 2, 'F' => 4, _ => 0 }),
        "page": integer("page", 1, 1_000_000)?, "page_size": integer("page_size", 12, 100)?
    }))
}

pub(super) fn execute(db: &Connection, request: &Value) -> ApiResult {
    let has_index: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='catalog_search' UNION ALL SELECT 1 FROM sqlite_temp_master WHERE name='catalog_search')", [], |r| r.get(0))?;
    if !has_index {
        db.execute_batch(&INDEX.replace(
            "CREATE VIRTUAL TABLE catalog_search",
            "CREATE VIRTUAL TABLE temp.catalog_search",
        ))?;
    }
    let has_summary: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='catalog_fce_aggregates' UNION ALL SELECT 1 FROM sqlite_temp_master WHERE name='catalog_fce_aggregates')", [], |r| r.get(0))?;
    if !has_summary {
        db.execute_batch(FCE_INDEX)?;
    }
    Ok(Json(
        rows(db, QUERY, vec![val(&request.to_string())])?.remove(0),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_browser_and_api_search_cases() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../sites/web/tests/fixtures/search.json"
        ))
        .unwrap();
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE catalog_courses(term_id TEXT,code TEXT,name TEXT,description TEXT,department TEXT,level INTEGER,units REAL,offered_in TEXT,payload_json TEXT,PRIMARY KEY(term_id,code)); CREATE TABLE catalog_fces(course_code TEXT,term_id TEXT,payload_json TEXT);").unwrap();
        for course in fixture["courses"].as_array().unwrap() {
            let mut payload = course.clone();
            payload["offered_terms"] = json!(["F26"]);
            payload["fce"] = json!({"overall_course":4,"hrs_per_week":12});
            for term in ["", "F26"] {
                db.execute(
                    "INSERT INTO catalog_courses VALUES(?,?,?,?,?,?,?,?,?)",
                    params![
                        term,
                        course["code"].as_str(),
                        course["name"].as_str(),
                        course["description"].as_str(),
                        course["department"].as_str(),
                        course["level"].as_i64(),
                        course["units"].as_f64(),
                        course["offered_in"].as_str(),
                        payload.to_string()
                    ],
                )
                .unwrap();
            }
        }
        db.execute_batch(FCE_INDEX).unwrap();
        for row in fixture["aggregates"].as_array().unwrap() {
            db.execute(
                "INSERT INTO catalog_fce_aggregates VALUES(?,?,?,?,?,?)",
                params![
                    row[0].as_i64(),
                    row[1].as_i64(),
                    row[2].as_str(),
                    row[3].as_f64(),
                    row[4].as_f64(),
                    row[5].as_str()
                ],
            )
            .unwrap();
        }
        for case in fixture["cases"].as_array().unwrap() {
            let params = case["params"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                .collect();
            let member = case["member"].as_bool().unwrap_or(false);
            let result = execute(&db, &request(&params, member).unwrap()).unwrap().0;
            let codes: Vec<_> = result["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|course| course["code"].clone())
                .collect();
            if let Some(expected) = case.get("codes") {
                assert_eq!(json!(codes), *expected, "{}", case["params"]);
            }
            if let Some(expected) = case.get("first") {
                assert_eq!(&codes[0], expected, "{}", case["params"]);
            }
            if let Some(expected) = case.get("total") {
                assert_eq!(&result["total"], expected);
            }
            if let Some(expected) = case.get("rating") {
                assert_eq!(&result["items"][0]["fce"]["overall_course"], expected);
            }
            if !member {
                assert!(
                    result["items"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .all(|course| course.get("fce").is_none())
                );
            }
        }
        // Also exercise the on-disk index produced by the catalog builder.
        db.execute_batch("DROP TABLE temp.catalog_search;").unwrap();
        db.execute_batch(INDEX).unwrap();
        assert_eq!(
            execute(&db, &request(&HashMap::new(), false).unwrap())
                .unwrap()
                .0["total"],
            5
        );
    }
    #[test]
    fn rejects_private_sorts_and_invalid_input_before_queries() {
        for (key, value) in [
            ("sort", "fce-desc"),
            ("min_fce", "4"),
            ("max_fce", "4"),
            ("page", "0"),
            ("page_size", "101"),
            ("level", "500.1"),
            ("min_units", "NaN"),
            ("fce_seasons", "FF"),
            ("codes", "15-100') OR 1=1"),
        ] {
            assert!(
                request(&HashMap::from([(key.into(), value.into())]), false).is_err(),
                "{key}"
            );
        }
    }
}
