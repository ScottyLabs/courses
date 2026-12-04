//! Central department labels, including legacy prefixes retained in course history.
use anyhow::{Context, Result};
use rusqlite::{Transaction, params};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn names() -> &'static BTreeMap<String, String> {
    static NAMES: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        serde_json::from_str(include_str!("../../catalog/departments.json"))
            .expect("valid department mapping")
    })
}

pub(super) fn apply(courses: &mut [Value]) -> Vec<String> {
    let mut missing = BTreeSet::new();
    for course in courses {
        let prefix = course["code"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(2)
            .collect::<String>();
        let name = names().get(&prefix).map_or_else(
            || {
                missing.insert(prefix.clone());
                prefix.as_str()
            },
            String::as_str,
        );
        course["department_code"] = json!(prefix);
        course["department"] = json!(name);
    }
    missing
        .into_iter()
        .map(|prefix| {
            format!("Unknown department prefix {prefix}; add its name to catalog/departments.json.")
        })
        .collect()
}

/// Include the complete mapping in every catalog, independently of course/term coverage.
pub(super) fn write(tx: &Transaction<'_>, courses: &[Value]) -> Result<()> {
    let mut insert =
        tx.prepare("INSERT OR IGNORE INTO catalog_departments(code,name) VALUES(?,?)")?;
    for (code, name) in names() {
        insert.execute(params![code, name])?;
    }
    // Unknown departments still join to a usable code fallback and are audited by apply().
    for course in courses {
        insert.execute(params![
            course["department_code"]
                .as_str()
                .context("missing department code")?,
            course["department"]
                .as_str()
                .context("missing department name")?,
        ])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn labels_are_indexed_without_changing_course_identifiers() {
        let mut courses = vec![
            json!({"code":"15-112","department":"15"}),
            json!({"code":"17-214","department":"17"}),
            json!({"code":"08-200","department":"08"}),
        ];
        assert!(apply(&mut courses).is_empty());
        assert_eq!(courses[0]["code"], "15-112");
        assert_eq!(courses[0]["department_code"], "15");
        assert_eq!(courses[0]["department"], "Computer Science");
        assert_eq!(courses[1]["department"], "Software and Societal Systems");
        assert_eq!(courses[2]["department"], "Institute for Software Research");
        assert_eq!(names().len(), 63);
        assert!(names().iter().all(|(prefix, name)| prefix.len() == 2
            && prefix.bytes().all(|b| b.is_ascii_digit())
            && !name.trim().is_empty()));
    }
    #[test]
    fn unknown_prefixes_remain_usable_and_are_reported_once() {
        let mut courses = vec![json!({"code":"01-100"}), json!({"code":"01-200"})];
        let warnings = apply(&mut courses);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("01"));
        assert_eq!(courses[0]["department"], "01");
        assert_eq!(courses[1]["department_code"], "01");
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        let tx = db.transaction().unwrap();
        tx.execute_batch(include_str!("../../catalog/schema.sql"))
            .unwrap();
        write(&tx, &courses).unwrap();
        assert_eq!(
            tx.query_row(
                "SELECT name FROM catalog_departments WHERE code='01'",
                [],
                |row| row.get::<_, String>(0)
            )
            .unwrap(),
            "01"
        );
    }
    #[test]
    fn names_and_codes_reach_sql_payloads_and_both_audiences() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("exported");
        let directory = source.join("student/courses_history/37120");
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join("info.json"),json!({"code":"37-120","name":"Qatar Grand Challenges","units":9,"offerings":[{"semesters":[{"year":2026,"semester":1}]}]}).to_string()).unwrap();
        let output = root.path().join("catalog");
        crate::catalog::build(&source, &output).unwrap();
        for file in [
            "public.sqlite",
            "member.sqlite",
            "public-browser.sqlite",
            "member-browser.sqlite",
        ] {
            let db = rusqlite::Connection::open(output.join(file)).unwrap();
            let (name,payload)=db.query_row("SELECT department,payload_json FROM catalog_courses WHERE term_id='' AND code='37-120'",[],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?))).unwrap();
            assert_eq!(name, "Qatar Campus-Wide Studies");
            assert_eq!(
                db.query_row(
                    "SELECT name FROM catalog_departments WHERE code='37'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
                name
            );
            assert_eq!(
                db.query_row("SELECT count(*) FROM catalog_departments", [], |row| row
                    .get::<_, i64>(0))
                    .unwrap(),
                names().len() as i64
            );
            assert_eq!(db.query_row("SELECT count(*) FROM catalog_coverage WHERE dataset='departments' AND term_id=''", [], |row| row.get::<_, i64>(0)).unwrap(), 1);
            assert_eq!(
                db.query_row(
                    "SELECT name FROM catalog_departments WHERE code='70'",
                    [],
                    |row| row.get::<_, String>(0)
                )
                .unwrap(),
                "Business Administration (Undergraduate)"
            );
            let payload: Value = serde_json::from_str(&payload).unwrap();
            assert_eq!(payload["department_code"], "37");
            assert_eq!(payload["department"], name);
            assert_eq!(
                db.query_row(
                    "SELECT department FROM catalog_search WHERE code='37-120'",
                    [],
                    |r| r.get::<_, String>(0)
                )
                .unwrap(),
                name
            );
        }
    }
}
