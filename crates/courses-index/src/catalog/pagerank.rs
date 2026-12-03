//! Compute prerequisite centrality once, before audience and term projection.
use serde_json::{Value, json};

use crate::load::pagerank::{PageRankResult, prerequisite_scores};

pub(super) fn compute(courses: &mut [Value]) -> PageRankResult {
    let dependencies: Vec<String> = courses
        .iter()
        .map(|course| {
            if let Some(codes) = course["prerequisite_codes"].as_array() {
                codes
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                course["prerequisites"].as_str().unwrap_or("").to_owned()
            }
        })
        .collect();
    let (scores, result) = prerequisite_scores(courses.iter().zip(&dependencies).map(
        |(course, dependencies)| {
            (
                course["code"].as_str().expect("normalized course code"),
                dependencies.as_str(),
            )
        },
    ));
    for (course, score) in courses.iter_mut().zip(scores) {
        course["pagerank"] = json!(score);
    }
    tracing::info!(
        courses = result.n_nodes,
        dependencies = result.n_edges,
        iterations = result.iterations_run,
        final_delta = result.final_delta,
        "Computed prerequisite PageRank"
    );
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeMap, fs, io::Read};

    #[test]
    fn builds_publish_identical_scores_in_all_audiences_terms_and_downloads() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("exported");
        for (code, prerequisites) in [
            ("15-100", ""),
            ("15-200", "15-100 or 15-100"),
            ("15-300", "15-200"),
            ("21-100", ""),
        ] {
            let dir = source.join("student/courses_history").join(code);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join("info.json"),
                json!({
                    "code": code, "name": code, "units": 12,
                    "prereqs": if code == "15-200" {
                        json!({"text": "", "raw_pre_req": prerequisites})
                    } else if code == "15-300" {
                        json!({"text": "15-200 and placement equivalent to 21-100", "course_codes": ["15-200"]})
                    } else { json!({"text": prerequisites}) },
                    "co_reqs": [{"code": "21-100"}],
                    "offerings": [{"semesters": [
                        {"year": 2026, "semester": 1},
                        {"year": 2026, "semester": 2},
                        {"year": 2026, "semester": 3},
                        {"year": 2025, "semester": 1}
                    ]}]
                })
                .to_string(),
            )
            .unwrap();
        }
        let output = root.path().join("catalog");
        crate::catalog::build(&source, &output).unwrap();
        let mut expected = BTreeMap::<String, f64>::new();
        for file in [
            "public.sqlite",
            "member.sqlite",
            "public-browser.sqlite",
            "member-browser.sqlite",
        ] {
            let db = rusqlite::Connection::open(output.join(file)).unwrap();
            let mut statement = db.prepare(
                "SELECT code, term_id, pagerank, payload_json FROM catalog_courses ORDER BY code, term_id"
            ).unwrap();
            let rows = statement
                .query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, f64>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })
                .unwrap();
            let mut count = 0;
            for row in rows {
                let (code, _, score, payload) = row.unwrap();
                assert!(score.is_finite() && score > 0.0);
                let payload: Value = serde_json::from_str(&payload).unwrap();
                assert_eq!(payload["pagerank"].as_f64(), Some(score));
                assert_eq!(*expected.entry(code).or_insert(score), score);
                count += 1;
            }
            assert_eq!(count, if file.contains("browser") { 16 } else { 20 });
        }
        assert!((expected.values().sum::<f64>() - 1.0).abs() < 1e-5);
        assert!(expected["15-100"] > expected["15-200"]);
        assert!(expected["15-200"] > expected["15-300"]);
        assert_eq!(expected["15-300"], expected["21-100"]);
        for audience in ["public", "member"] {
            let bytes = fs::read(output.join(format!("{audience}-browser.sqlite.gz"))).unwrap();
            let mut decoded = Vec::new();
            flate2::read::GzDecoder::new(bytes.as_slice())
                .read_to_end(&mut decoded)
                .unwrap();
            assert_eq!(
                decoded,
                fs::read(output.join(format!("{audience}-browser.sqlite"))).unwrap()
            );
        }
        let report: Value =
            serde_json::from_slice(&fs::read(output.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["pagerank"]["n_nodes"], 4);
        assert_eq!(report["pagerank"]["n_edges"], 2);
        // Rebuilding the same source preserves scores.
        crate::catalog::build(&source, &output).unwrap();
        let db = rusqlite::Connection::open(output.join("public.sqlite")).unwrap();
        let mut legacy = crate::load::load_courses(&source.join("student/courses_history"))
            .unwrap()
            .courses;
        crate::load::compute_pagerank(&mut legacy);
        for course in legacy {
            assert_eq!(f64::from(course.pagerank), expected[&course.code]);
        }
        for (code, score) in expected {
            assert_eq!(
                db.query_row(
                    "SELECT pagerank FROM catalog_courses WHERE code=? AND term_id=''",
                    [code],
                    |row| row.get::<_, f64>(0)
                )
                .unwrap(),
                score
            );
        }
    }
}
