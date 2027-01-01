//! Conservative instructor identity links and compact, all-history member FCE summaries.
use super::fce::METRICS;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn write_summary(
    tx: &rusqlite::Transaction<'_>,
    instructor: &Value,
    summary: &Value,
) -> anyhow::Result<()> {
    use rusqlite::types::Value as SqlValue;
    let sql_value = |value: &Value| match value {
        Value::String(value) => SqlValue::Text(value.clone()),
        Value::Bool(value) => SqlValue::Integer(i64::from(*value)),
        Value::Number(value) => value
            .as_i64()
            .map(SqlValue::Integer)
            .unwrap_or_else(|| SqlValue::Real(value.as_f64().unwrap())),
        _ => SqlValue::Null,
    };
    let mut values = vec![sql_value(&instructor["id"])];
    for key in [
        "term_id",
        "course_code",
        "course_name",
        "department",
        "in_catalog",
        "observations",
        "n_responses",
        "total_students",
    ] {
        values.push(sql_value(&summary[key]));
    }
    for (key, _) in METRICS {
        values.push(sql_value(&summary[key]));
    }
    for (key, _) in METRICS {
        values.push(sql_value(&summary["weights"][key]));
    }
    let sql = format!(
        "INSERT INTO catalog_instructor_fce_data VALUES({})",
        vec!["?"; values.len()].join(",")
    );
    tx.prepare_cached(&sql)?
        .execute(rusqlite::params_from_iter(values))?;
    Ok(())
}

#[derive(Default, Serialize)]
pub(super) struct Audit {
    pub linked_rows: usize,
    pub matched_rows: usize,
    pub fce_only_rows: usize,
    pub ambiguous_rows: usize,
    pub unnamed_rows: usize,
    pub ta_rows: usize,
    pub invalid_course_rows: usize,
    pub summaries: usize,
}

fn letters(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect()
}

pub(super) fn valid_name(name: &str) -> bool {
    if ["n/a", "n/a n/a", "n/a, n/a"].contains(&name.trim().to_lowercase().as_str()) {
        return false;
    }
    let key = letters(name);
    !key.is_empty()
        && ![
            "none",
            "nonenone",
            "null",
            "nullnull",
            "tba",
            "tbatba",
            "tbd",
            "staff",
            "staffstaff",
            "unknown",
            "instructor",
            "noinstructor",
            "tobedetermined",
            "tobeannounced",
        ]
        .contains(&key.as_str())
}

fn display_name(raw: &str) -> String {
    let reordered = raw.split_once(',').map_or_else(
        || raw.to_owned(),
        |(last, first)| format!("{} {}", first.trim(), last.trim()),
    );
    reordered
        .split_whitespace()
        .map(|word| {
            if word.chars().any(char::is_lowercase) {
                return word.to_owned();
            }
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn name_id(raw: &str, namespace: &str) -> String {
    format!("{namespace}:{:x}", Sha256::digest(name_key(raw)))
}

fn name_key(raw: &str) -> String {
    display_name(raw)
        .split_whitespace()
        .map(letters)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn parts(raw: &str) -> (String, String) {
    if let Some((last, first)) = raw.split_once(',') {
        (
            letters(first.split_whitespace().next().unwrap_or("")),
            letters(last),
        )
    } else {
        let words: Vec<_> = raw.split_whitespace().collect();
        (
            letters(words.first().copied().unwrap_or("")),
            letters(words.last().copied().unwrap_or("")),
        )
    }
}

fn term_order(term: &str) -> i64 {
    let year = term
        .get(1..)
        .and_then(|year| year.parse::<i64>().ok())
        .unwrap_or(0);
    year * 3
        + match term.as_bytes().first() {
            Some(b'F') => 2,
            Some(b'M') => 1,
            _ => 0,
        }
}

fn course_codes(person: &Value) -> BTreeSet<String> {
    person["courses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn summarize(code: &str, term: &str, rows: &[&Value], course: Option<&&Value>) -> Value {
    let count = |key: &str| {
        rows.iter()
            .map(|row| row[key].as_u64())
            .collect::<Option<Vec<_>>>()
            .map(|values| values.into_iter().sum::<u64>())
    };
    let responses = count("n_responses");
    let students = count("total_students");
    let mut summary = json!({
        "course_code": code, "term_id": term, "observations": rows.len(),
        "course_name": course.and_then(|course| course["name"].as_str()).filter(|name| !name.is_empty()).or_else(|| rows.iter().find_map(|row| row["course_name"].as_str().filter(|name| !name.is_empty()))).unwrap_or(code),
        "department": course.and_then(|course| course["department"].as_str()).unwrap_or(""),
        "in_catalog": course.is_some(), "n_responses": responses, "total_students": students,
        "weights": {},
    });
    for (key, _) in METRICS {
        let mut sum = 0.0;
        let mut weight = 0;
        if key == "response_rate" {
            if let (Some(responses), Some(students)) = (responses, students)
                && students > 0
            {
                sum = responses as f64 * 100.;
                weight = students;
            }
        } else {
            for row in rows {
                if let (Some(value), Some(responses)) =
                    (row[key].as_f64(), row["n_responses"].as_u64())
                    && responses > 0
                {
                    sum += value * responses as f64;
                    weight += responses;
                }
            }
        }
        summary[key] = if weight > 0 {
            json!(sum / weight as f64)
        } else {
            Value::Null
        };
        summary["weights"][key] = json!(weight);
    }
    summary
}

pub(super) fn apply(courses: &[Value], instructors: &mut Vec<Value>, fces: &mut [Value]) -> Audit {
    let mut audit = Audit::default();
    instructors.retain(|person| person["name"].as_str().is_some_and(valid_name));
    let mut people: BTreeMap<String, Value> = instructors
        .drain(..)
        .map(|person| (person["id"].as_str().unwrap().to_owned(), person))
        .collect();
    let original: Vec<_> = people
        .iter()
        .map(|(id, person)| {
            (
                id.clone(),
                person["name"].as_str().unwrap().to_owned(),
                course_codes(person),
            )
        })
        .collect();
    let mut exact: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut surname: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, (_, name, _)) in original.iter().enumerate() {
        exact.entry(name_key(name)).or_default().push(index);
        surname.entry(parts(name).1).or_default().push(index);
    }
    for row in fces.iter_mut() {
        row["instructor_id"] = Value::Null;
        if row["college"] == "Teaching Assistants" {
            audit.ta_rows += 1;
            continue;
        }
        let name = row["instructor"].as_str().unwrap_or("");
        if !valid_name(name) {
            audit.unnamed_rows += 1;
            continue;
        }
        let display = display_name(name);
        let Some(code) = row["course_code"]
            .as_str()
            .filter(|code| !code.is_empty())
            .map(str::to_owned)
        else {
            audit.invalid_course_rows += 1;
            continue;
        };
        let candidates = exact.get(&name_key(name)).cloned().unwrap_or_default();
        let (first, last) = parts(name);
        let candidates = if candidates.len() == 1 {
            candidates
        } else {
            let pool = if candidates.is_empty() {
                surname.get(&last).cloned().unwrap_or_default()
            } else {
                candidates
            };
            pool.into_iter()
                .filter(|&index| {
                    let (_, candidate, codes) = &original[index];
                    let (candidate_first, _) = parts(candidate);
                    codes.contains(&code)
                        && (first == candidate_first
                            || ((first.chars().count() == 1
                                || candidate_first.chars().count() == 1)
                                && first.chars().next() == candidate_first.chars().next()))
                })
                .collect()
        };
        let id = if candidates.len() == 1 {
            audit.matched_rows += 1;
            original[candidates[0]].0.clone()
        } else {
            if candidates.len() > 1 {
                audit.ambiguous_rows += 1;
            }
            audit.fce_only_rows += 1;
            name_id(name, "fce")
        };
        let person = people
            .entry(id.clone())
            .or_insert_with(|| json!({"id":id, "name":display, "courses":[], "source":"fce"}));
        let codes = person["courses"].as_array_mut().unwrap();
        if !codes.iter().any(|value| value == &code) {
            codes.push(json!(code));
        }
        row["instructor_id"] = json!(id);
        audit.linked_rows += 1;
    }
    let course_map: BTreeMap<_, _> = courses
        .iter()
        .filter_map(|course| Some((course["code"].as_str()?, course)))
        .collect();
    let mut groups: BTreeMap<(&str, &str, &str), Vec<&Value>> = BTreeMap::new();
    for row in fces.iter() {
        if let (Some(id), Some(term), Some(code)) = (
            row["instructor_id"].as_str(),
            row["term_id"].as_str(),
            row["course_code"].as_str(),
        ) {
            groups.entry((id, term, code)).or_default().push(row);
        }
    }
    let mut histories: BTreeMap<&str, Vec<Value>> = BTreeMap::new();
    for ((id, term, code), rows) in groups {
        histories
            .entry(id)
            .or_default()
            .push(summarize(code, term, &rows, course_map.get(code)));
        audit.summaries += 1;
    }
    for (id, person) in &mut people {
        let name = person["name"].as_str().unwrap();
        let mut activity = 0;
        let mut departments = BTreeSet::new();
        for code in course_codes(person) {
            if let Some(course) = course_map.get(code.as_str()) {
                if let Some(department) = course["department"].as_str() {
                    departments.insert(department);
                }
                for (term, sections) in course["sections_by_term"].as_object().into_iter().flatten()
                {
                    if sections.as_array().into_iter().flatten().any(|section| {
                        section["instructors"]
                            .as_array()
                            .is_some_and(|names| names.iter().any(|value| value == name))
                    }) {
                        activity = activity.max(term_order(term));
                    }
                }
            }
        }
        let mut history = histories.remove(id.as_str()).unwrap_or_default();
        history.sort_by_key(|row| {
            (
                std::cmp::Reverse(term_order(row["term_id"].as_str().unwrap())),
                row["course_code"].as_str().unwrap().to_owned(),
            )
        });
        for row in &history {
            activity = activity.max(term_order(row["term_id"].as_str().unwrap()));
        }
        person["department"] = json!(departments.into_iter().collect::<Vec<_>>().join(" · "));
        person["fce_history"] = json!(history);
        person["fce_history_version"] = json!(1);
        person["activity_order"] = json!(activity);
        person["has_activity"] = json!(activity > 0);
    }
    *instructors = people.into_values().collect();
    audit
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(name: &str, responses: u64, students: u64, score: Value) -> Value {
        json!({"instructor":name,"course_code":"15-100","term_id":"F26","college":"SCS","n_responses":responses,"total_students":students,"overall_teaching":score,"overall_course":score,"hrs_per_week":score})
    }

    #[test]
    fn summaries_keep_all_history_metric_weights_and_no_response_rows() {
        let mut people = vec![json!({"id":"1","name":"Ada Lovelace","courses":["15-100"]})];
        let mut rows = vec![
            observation("LOVELACE, ADA", 1, 10, json!(1.)),
            observation("Ada Lovelace", 3, 10, json!(5.)),
            observation("LOVELACE, ADA", 0, 10, Value::Null),
        ];
        rows[0]["clarity"] = json!(2.);
        rows[1]["clarity"] = Value::Null;
        let mut old = observation("LOVELACE, ADA", 2, 4, json!(3.));
        old["term_id"] = json!("F10");
        rows.push(old);
        let audit = apply(&[], &mut people, &mut rows);
        assert_eq!(audit.linked_rows, 4);
        assert!(rows.iter().all(|row| row["instructor_id"] == "1"));
        assert_eq!(people[0]["fce_history"].as_array().unwrap().len(), 2);
        let summary = &people[0]["fce_history"][0];
        assert_eq!(summary["overall_teaching"], 4.);
        assert_eq!(summary["clarity"], 2.);
        assert_eq!(summary["weights"]["overall_teaching"], 4);
        assert_eq!(summary["weights"]["clarity"], 1);
        assert_eq!(summary["n_responses"], 4);
        assert_eq!(summary["observations"], 3);
        assert!((summary["response_rate"].as_f64().unwrap() - 100. * 4. / 30.).abs() < 1e-10);
    }

    #[test]
    fn identities_never_merge_different_full_first_names_or_ambiguous_people() {
        assert!(valid_name("Na"));
        assert!(valid_name("Nana"));
        assert!(!valid_name("N/A"));
        assert_ne!(name_id("Ann Abel", "fce"), name_id("Anna Bel", "fce"));
        let people = vec![
            json!({"id":"1","name":"John Smith","courses":["15-100"]}),
            json!({"id":"2","name":"John Smith","courses":["15-100"]}),
        ];
        let mut first = people.clone();
        let mut rows = vec![
            observation("SMITH, JOHN", 1, 2, json!(4.)),
            observation("SMITH, JANE", 1, 2, json!(5.)),
            observation("NO RECORD, HISTORICAL", 1, 2, json!(3.)),
        ];
        let audit = apply(&[], &mut first, &mut rows);
        assert_eq!(audit.ambiguous_rows, 1);
        assert!(
            rows.iter()
                .all(|row| row["instructor_id"].as_str().unwrap().starts_with("fce:"))
        );
        assert_ne!(rows[0]["instructor_id"], rows[1]["instructor_id"]);
        let ids: Vec<_> = rows
            .iter()
            .map(|row| row["instructor_id"].clone())
            .collect();
        let mut second = people;
        apply(&[], &mut second, &mut rows);
        assert_eq!(
            ids,
            rows.iter()
                .map(|row| row["instructor_id"].clone())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            first
                .iter()
                .filter(|person| person["has_activity"] == true)
                .count(),
            3
        );
    }

    #[test]
    fn unnamed_and_ta_rows_remain_unattributed_and_missing_counts_are_not_zero() {
        let mut people = vec![json!({"id":"1","name":"[] []","courses":[]})];
        let mut ta = observation("TA PERSON", 10, 10, json!(1.));
        ta["college"] = json!("Teaching Assistants");
        let mut row = observation("REAL, PERSON", 1, 2, json!(4.));
        row["total_students"] = Value::Null;
        let mut rows = vec![observation("[] []", 1, 1, json!(5.)), ta, row];
        let audit = apply(&[], &mut people, &mut rows);
        assert_eq!(
            (audit.unnamed_rows, audit.ta_rows, audit.linked_rows),
            (1, 1, 1)
        );
        assert!(rows[0]["instructor_id"].is_null());
        assert!(rows[1]["instructor_id"].is_null());
        assert_eq!(people.len(), 1);
        assert!(people[0]["fce_history"][0]["response_rate"].is_null());
        assert!(people[0]["fce_history"][0]["total_students"].is_null());
    }

    #[test]
    fn new_artifacts_preserve_summaries_in_member_downloads_only_and_clean_placeholders() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("exported/student/courses_history/15100");
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("info.json"),json!({"code":"15-100","name":"Computing","units":12,"offerings":[{"semesters":[{"year":2026,"semester":1}]}],"instructors":[{"id":1,"first_name":[],"last_name":[]},{"id":2,"first_name":"Ada","last_name":"Lovelace"}]}).to_string()).unwrap();
        let csv = root.path().join("fces.csv");
        std::fs::write(&csv,"Year,Semester,Course ID,Section,Instructor,# Responses,Total # Students,Overall teaching rate\n2010,Fall,15100,A,\"LOVELACE, ADA\",2,4,4\n").unwrap();
        let output = root.path().join("catalog");
        super::super::build_with_fces(&root.path().join("exported"), &output, Some(&csv)).unwrap();
        for audience in ["member", "member-browser", "public", "public-browser"] {
            let db = rusqlite::Connection::open(output.join(format!("{audience}.sqlite"))).unwrap();
            let count: i64 = db
                .query_row("SELECT count(*) FROM catalog_instructor_fces", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, i64::from(audience.starts_with("member")));
            let invalid: i64 = db
                .query_row(
                    "SELECT count(*) FROM catalog_instructors WHERE name LIKE '%[]%' OR name=''",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(invalid, 0);
        }
    }
}
