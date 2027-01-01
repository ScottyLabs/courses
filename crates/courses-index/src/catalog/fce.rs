//! Preserve FCE observations and calculate response-weighted course summaries.
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

pub(super) const METRICS: [(&str, &str); 11] = [
    ("hrs_per_week", "Hrs Per Week"),
    ("interest", "Interest in student learning"),
    ("clarity", "Clearly explain course requirements"),
    ("objectives", "Clear learning objectives & goals"),
    (
        "feedback",
        "Instructor provides feedback to students to improve",
    ),
    ("importance", "Demonstrate importance of subject matter"),
    ("explanation", "Explains subject matter of course"),
    ("respect", "Show respect for all students"),
    ("overall_teaching", "Overall teaching rate"),
    ("overall_course", "Overall course rate"),
    ("response_rate", "Response Rate"),
];

pub(super) fn load(path: &Path, courses: &mut [Value]) -> Result<Vec<Value>> {
    let mut reader = csv::Reader::from_path(path)?;
    let headers = reader.headers()?.clone();
    for field in [
        "Year",
        "Semester",
        "Course ID",
        "Section",
        "Instructor",
        "# Responses",
        "Total # Students",
    ] {
        ensure!(
            headers.iter().any(|header| header == field),
            "Missing FCE column: {field}"
        );
    }
    let mut rows = Vec::new();
    for (index, raw) in reader.deserialize::<BTreeMap<String, String>>().enumerate() {
        let raw = raw.with_context(|| format!("reading FCE CSV row {}", index + 2))?;
        let get = |key: &str| raw.get(key).map_or("", |text| text.trim());
        let year: u16 = get("Year").parse().context("Invalid FCE year")?;
        let season = match get("Semester") {
            "Fall" => 'F',
            "Spring" => 'S',
            "Summer" => 'M',
            other => anyhow::bail!("Invalid FCE semester: {other}"),
        };
        let code = crate::load::fce::normalize_code(get("Course ID"));
        let mut row = json!({
            "source_row": index + 2, "course_code": code, "term_id": format!("{season}{:02}", year % 100),
            "year": year, "semester": get("Semester"), "section": get("Section"), "instructor": get("Instructor"),
            "college": get("College"), "department": get("Dept"), "course_name": get("Course Name"),
            "course_level": get("Course Level"), "raw_course_number": get("Course ID"),
        });
        for (key, column) in [
            ("n_responses", "# Responses"),
            ("total_students", "Total # Students"),
        ] {
            row[key] = if get(column).is_empty() {
                Value::Null
            } else {
                json!(
                    get(column)
                        .parse::<u32>()
                        .with_context(|| format!("Invalid FCE {column}"))?
                )
            };
        }
        for (key, column) in METRICS {
            row[key] = if get(column).is_empty() {
                Value::Null
            } else {
                let number: f64 = get(column)
                    .parse()
                    .with_context(|| format!("Invalid FCE {column}"))?;
                ensure!(number.is_finite(), "Non-finite FCE value");
                json!(number)
            };
        }
        rows.push(row);
    }
    ensure!(!rows.is_empty(), "FCE source is empty");
    let mut by_course = BTreeMap::<String, Vec<&Value>>::new();
    for row in &rows {
        if let Some(code) = row["course_code"].as_str() {
            by_course.entry(code.into()).or_default().push(row);
        }
    }
    for course in courses {
        let Some(observations) = course["code"].as_str().and_then(|code| by_course.get(code))
        else {
            continue;
        };
        let terms: BTreeSet<_> = observations
            .iter()
            .filter(|row| row["college"] != "Teaching Assistants")
            .map(|row| {
                let term = row["term_id"].as_str().unwrap();
                (
                    row["year"].as_u64().unwrap(),
                    match term.as_bytes()[0] {
                        b'F' => 3,
                        b'M' => 2,
                        _ => 1,
                    },
                    term,
                )
            })
            .collect();
        let recent: Vec<_> = terms
            .into_iter()
            .rev()
            .take(4)
            .map(|(_, _, term)| term)
            .collect();
        let selected: Vec<_> = observations
            .iter()
            .filter(|row| {
                recent.contains(&row["term_id"].as_str().unwrap())
                    && row["college"] != "Teaching Assistants"
            })
            .collect();
        let mut aggregate = json!({"terms": recent, "observations": selected.len(), "aggregation": "response_weighted"});
        for (key, _) in METRICS {
            let mut sum = 0.0;
            let mut weight = 0.0;
            for row in &selected {
                if let (Some(value), Some(responses)) =
                    (row[key].as_f64(), row["n_responses"].as_u64())
                    && responses > 0
                {
                    sum += value * responses as f64;
                    weight += responses as f64;
                }
            }
            aggregate[key] = if weight > 0.0 {
                json!(sum / weight)
            } else {
                Value::Null
            };
        }
        course["fce"] = aggregate;
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn fces_preserve_observations_weight_scores_and_never_enter_public_files() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("exported");
        let course = source.join("student/courses_history/15112");
        fs::create_dir_all(&course).unwrap();
        fs::write(course.join("info.json"), json!({"code":"15-112", "name":"Programming", "units":12, "offerings":[{"semesters":[{"year":2026,"semester":2}]}]}).to_string()).unwrap();
        let csv = root.path().join("fces.csv");
        fs::write(&csv, "Year,Semester,Course ID,Section,Instructor,# Responses,Total # Students,Overall course rate,Hrs Per Week,College\n2026,Spring,15112,A,PRIVATE-FCE-INSTRUCTOR,3,10,5,8,Science\n2026,Spring,15-112,B,Other,1,5,1,4,Science\n2026,Spring,15112,C,No responses,0,99,,,Science\n2026,Spring,99999,A,Orphan,1,5,3,2,Science\n").unwrap();
        let output = root.path().join("catalog");
        crate::catalog::build_with_fces(&source, &output, Some(&csv)).unwrap();
        for file in ["member.sqlite", "member-browser.sqlite"] {
            let db = rusqlite::Connection::open(output.join(file)).unwrap();
            assert_eq!(
                db.query_row("SELECT count(*) FROM catalog_fces", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                if file == "member.sqlite" { 4 } else { 0 }
            );
            let payload: String = db
                .query_row(
                    "SELECT payload_json FROM catalog_courses WHERE code='15-112' AND term_id=''",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            let payload: Value = serde_json::from_str(&payload).unwrap();
            assert_eq!(payload["fce"]["overall_course"], 4.0);
            assert_eq!(payload["fce"]["hrs_per_week"], 7.0);
            assert!(payload["fce"]["overall_teaching"].is_null());
            assert_eq!(payload["fce"]["terms"], json!(["S26"]));
            if file == "member-browser.sqlite" {
                assert_eq!(
                    db.query_row("SELECT count(*) FROM catalog_fce_summary", [], |r| r
                        .get::<_, i64>(0))
                        .unwrap(),
                    0
                );
                assert!(
                    db.query_row("SELECT count(*) FROM catalog_fce_aggregates", [], |r| r
                        .get::<_, i64>(0))
                        .unwrap()
                        > 0
                );
                continue;
            }
            let no_responses: String = db
                .query_row(
                    "SELECT payload_json FROM catalog_fces WHERE section='C'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            let row: Value = serde_json::from_str(&no_responses).unwrap();
            assert_eq!(row["total_students"], 99);
            assert!(row["overall_course"].is_null());
        }
        for file in ["public.sqlite", "public-browser.sqlite"] {
            let db = rusqlite::Connection::open(output.join(file)).unwrap();
            assert_eq!(
                db.query_row("SELECT count(*) FROM catalog_fces", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                0
            );
            assert_eq!(
                db.query_row(
                    "SELECT count(*) FROM catalog_courses WHERE overall_course IS NOT NULL",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
                0
            );
            assert!(
                !fs::read(output.join(file))
                    .unwrap()
                    .windows(b"PRIVATE-FCE-INSTRUCTOR".len())
                    .any(|bytes| bytes == b"PRIVATE-FCE-INSTRUCTOR")
            );
        }
    }
}
