//! A private plan can extend beyond published terms and has no section selections.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Deserialize, Serialize)]
pub struct DegreePlan {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    revision: i64,
    start: u16,
    courses: Vec<PlannedCourse>,
    programs: Vec<String>,
    goals: Vec<Goal>,
    units: u16,
}

#[derive(Deserialize, Serialize)]
struct PlannedCourse {
    code: String,
    term: String,
}

#[derive(Deserialize, Serialize)]
struct Goal {
    label: String,
    codes: Vec<String>,
    count: usize,
}

fn valid_code(code: &str) -> bool {
    code.len() == 6
        && code.as_bytes()[2] == b'-'
        && code
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 2 || b.is_ascii_digit())
}

impl DegreePlan {
    fn validate(&self) -> Result<(), ApiError> {
        if !(2000..=2095).contains(&self.start)
            || self.units > 2000
            || self.programs.len() > 10
            || self.programs.iter().collect::<HashSet<_>>().len() != self.programs.len()
            || self
                .programs
                .iter()
                .any(|id| id.is_empty() || id.contains(',') || id.len() > 120)
            || self.courses.len() > 300
            || self.goals.len() > 150
        {
            return Err(bad("Invalid degree plan or plan limit reached"));
        }
        let mut seen = HashSet::new();
        for course in &self.courses {
            let term = course.term.as_bytes();
            if !valid_code(&course.code)
                || !seen.insert(&course.code)
                || term.len() != 3
                || !matches!(term[0], b'F' | b'S' | b'M')
                || !term[1..].iter().all(u8::is_ascii_digit)
            {
                return Err(bad("Invalid semester or duplicate course"));
            }
            let year = 2000 + u16::from(term[1] - b'0') * 10 + u16::from(term[2] - b'0');
            let fall = year - u16::from(term[0] != b'F');
            if !(self.start..self.start + 4).contains(&fall) {
                return Err(bad("Course outside the four-year plan"));
            }
        }
        for goal in &self.goals {
            if goal.label.trim().is_empty()
                || goal.label.len() > 240
                || goal.codes.len() > 200
                || goal.count == 0
                || goal.count > goal.codes.len()
                || goal.codes.iter().any(|code| !valid_code(code))
                || goal.codes.iter().collect::<HashSet<_>>().len() != goal.codes.len()
            {
                return Err(bad("Invalid course requirement"));
            }
        }
        Ok(())
    }
}

pub async fn degree_plans(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    let owner = require(user)?.subject;
    let db = user_db(&b)?;
    Ok(Json(Value::Array(rows(
        &db,
        "SELECT payload FROM degree_plans WHERE owner=? ORDER BY rowid",
        vec![val(&owner)],
    )?)))
}

// Older clients only know about the original plan. Never redirect a stale edit to a different plan.
pub async fn degree_plan(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
) -> ApiResult {
    let owner = require(user)?.subject;
    let db = user_db(&b)?;
    let plan = rows(
        &db,
        "SELECT payload FROM degree_plans WHERE owner=? AND id='original'",
        vec![val(&owner)],
    )?;
    Ok(Json(plan.into_iter().next().unwrap_or(Value::Null)))
}

pub async fn create_degree_plan(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Json(mut plan): Json<DegreePlan>,
) -> ApiResult {
    let owner = require(user)?.subject;
    if plan.revision != 0 || !plan.id.is_empty() {
        return Err(bad("A new plan cannot replace an existing plan"));
    }
    plan.id = uuid::Uuid::new_v4().to_string();
    write_plan(&b, &owner, plan)
}

pub async fn save_degree_plan(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Json(mut plan): Json<DegreePlan>,
) -> ApiResult {
    let owner = require(user)?.subject;
    if plan.id.is_empty() {
        plan.id = "original".into();
        if plan.name.is_empty() {
            plan.name = "My plan".into();
        }
    } else if plan.revision <= 0 {
        return Err(bad("A saved plan needs a positive revision"));
    }
    write_plan(&b, &owner, plan)
}

fn conflict() -> ApiError {
    ApiError(
        StatusCode::CONFLICT,
        "This plan changed elsewhere. Reload to see the latest version.".into(),
    )
}

fn write_plan(b: &Backend, owner: &str, mut plan: DegreePlan) -> ApiResult {
    plan.validate()?;
    plan.name = plan.name.trim().to_owned();
    if plan.name.is_empty() || plan.name.chars().count() > 80 {
        return Err(bad("Plan names must be 1 to 80 characters"));
    }
    let revision = plan.revision;
    plan.revision = revision
        .checked_add(1)
        .ok_or_else(|| bad("Invalid revision"))?;
    let payload = json!(plan);
    let db = user_db(b)?;
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM degree_plans WHERE owner=? AND id<>? AND json_extract(payload,'$.name')=? COLLATE NOCASE)",
        params![owner, plan.id, plan.name], |row| row.get::<_,bool>(0)
    )? {
        return Err(bad("You already have a plan with this name"));
    }
    let sql = if revision == 0 {
        "INSERT OR IGNORE INTO degree_plans(owner,id,payload,revision) VALUES(?1,?2,?3,?4)"
    } else {
        "UPDATE degree_plans SET payload=?3,revision=?4 WHERE owner=?1 AND id=?2 AND revision=?4-1"
    };
    if db.execute(
        sql,
        params![owner, plan.id, payload.to_string(), plan.revision],
    )? == 0
    {
        return Err(conflict());
    }
    Ok(Json(payload))
}

#[derive(Deserialize)]
pub struct PlanVersion {
    revision: i64,
}

pub async fn delete_degree_plan(
    user: Result<CurrentUser, StatusCode>,
    Extension(b): Extension<Backend>,
    Path(id): Path<String>,
    Query(version): Query<PlanVersion>,
) -> ApiResult {
    let owner = require(user)?.subject;
    let db = user_db(&b)?;
    if db.execute(
        "DELETE FROM degree_plans WHERE owner=? AND id=? AND revision=?",
        params![owner, id, version.revision],
    )? == 0
    {
        return Err(conflict());
    }
    Ok(Json(Value::Null))
}
