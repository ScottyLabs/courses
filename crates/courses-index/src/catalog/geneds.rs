//! Public approved-course mappings, independent of Stellic scheduling flags.
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Source {
    source_url: String,
    retrieved_at: String,
    source_sha256: String,
    #[serde(default)]
    course_sets: BTreeMap<String, BTreeSet<String>>,
    #[serde(default)]
    eligibility_term: Option<String>,
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    college: String,
    category: String,
    #[serde(default)]
    curriculum: String,
    #[serde(default)]
    courses: BTreeSet<String>,
    #[serde(default)]
    course_set: Option<String>,
    #[serde(default)]
    program_id: Option<u64>,
    #[serde(default)]
    audit_id: Option<u64>,
}

pub(super) fn apply(courses: &mut [Value]) -> Result<Vec<Value>> {
    apply_source(courses, include_str!("../../catalog/geneds.json"))
}

fn apply_source(courses: &mut [Value], raw: &str) -> Result<Vec<Value>> {
    let source: Source = serde_json::from_str(raw)?;
    let mut memberships = BTreeMap::<String, BTreeSet<String>>::new();
    let mut ids = BTreeSet::new();
    let known: BTreeSet<_> = courses
        .iter()
        .filter_map(|course| course["code"].as_str())
        .map(str::to_owned)
        .collect();
    let mut categories = Vec::new();
    for category in source.categories {
        let approved = if let Some(key) = &category.course_set {
            source
                .course_sets
                .get(key)
                .context("missing GenEd course set")?
        } else {
            &category.courses
        };
        ensure!(ids.insert(category.id.clone()), "duplicate GenEd category");
        ensure!(
            !category.id.is_empty()
                && !category.college.is_empty()
                && !category.category.is_empty()
                && !approved.is_empty(),
            "empty GenEd category"
        );
        let matched: Vec<_> = approved.intersection(&known).cloned().collect();
        for code in &matched {
            memberships
                .entry(code.clone())
                .or_default()
                .insert(category.id.clone());
        }
        if matched.is_empty() {
            tracing::warn!(category = %category.id, "No approved GenEd courses in this catalog");
            continue;
        }
        let label = if category.curriculum.is_empty() {
            category.category.clone()
        } else {
            format!("{} - {}", category.curriculum, category.category)
        };
        let mut navigation =
            super::gened_navigation::navigation(&category.curriculum, &category.category);
        navigation["equivalenceKey"] = json!(format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&json!([
                category.college,
                category.curriculum,
                category.category,
                navigation["requirementPath"],
                category.program_id,
                category.audit_id,
                source.eligibility_term,
                approved
            ]))?)
        ));
        categories.push(json!({
            "id": category.id,
            "name": format!("{}: {label}", category.college),
            "college": category.college, "category": category.category,
            "curriculum": category.curriculum, "eligibility_term": source.eligibility_term,
            "navigation": navigation,
            "program_id": category.program_id, "audit_id": category.audit_id,
            "courses": matched, "source_url": source.source_url,
            "retrieved_at": source.retrieved_at, "source_sha256": source.source_sha256,
        }));
    }
    for course in courses {
        course["gened_tags"] = json!(
            memberships
                .get(course["code"].as_str().unwrap_or(""))
                .cloned()
                .unwrap_or_default()
        );
    }
    Ok(categories)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_equivalence_preserves_ids_and_distinct_course_sets() {
        let mut courses = vec![json!({"code":"76-101"}), json!({"code":"76-102"})];
        let category = |id: &str, approved: Value| json!({"id":id,"college":"SCS","curriculum":"EY2023+ SCS - General Education","category":"Writing","courses":approved});
        let source = json!({"source_url":"https://example.test","retrieved_at":"now","source_sha256":"test","eligibility_term":"S27","categories":[
            category("one",json!(["76-101"])), category("duplicate",json!(["76-101"])), category("different",json!(["76-102"]))
        ]});
        let categories = apply_source(&mut courses, &source.to_string()).unwrap();
        assert_eq!(categories.len(), 3);
        assert_eq!(
            categories[0]["navigation"]["equivalenceKey"],
            categories[1]["navigation"]["equivalenceKey"]
        );
        assert_ne!(
            categories[0]["navigation"]["equivalenceKey"],
            categories[2]["navigation"]["equivalenceKey"]
        );
        assert_eq!(courses[0]["gened_tags"], json!(["duplicate", "one"]));
        assert_eq!(categories[0]["category"], "Writing");
    }

    #[test]
    fn bundled_curricula_expand_shared_course_sets_without_inventing_unknown_courses() {
        let mut courses = vec![json!({"code":"76-101"}), json!({"code":"15-112"})];
        let categories = apply(&mut courses).unwrap();
        assert!(
            categories
                .iter()
                .any(|category| category["college"] == "Dietrich")
        );
        assert!(
            categories
                .iter()
                .any(|category| category["college"] == "SCS")
        );
        assert!(categories.iter().all(|category| {
            category["eligibility_term"]
                .as_str()
                .is_some_and(|term| term.len() == 3)
        }));
        assert!(
            categories
                .iter()
                .all(|category| !category["curriculum"].as_str().unwrap().is_empty())
        );
        assert!(!courses[0]["gened_tags"].as_array().unwrap().is_empty());
    }

    #[test]
    fn approved_lists_replace_scheduling_flags_and_preserve_multiple_memberships() {
        let mut courses = vec![
            json!({"code":"85-110", "gened_tags":["specific_sem"]}),
            json!({"code":"76-101"}),
            json!({"code":"15-112", "gened_tags":["intermittent"]}),
        ];
        let fixture = json!({"source_url":"https://www.cmu.edu", "retrieved_at":"2026-12-04", "source_sha256":"fixture", "categories":[
            {"id":"scs:writing","college":"SCS","category":"Writing","courses":["76-101"]},
            {"id":"scs:1","college":"SCS","category":"Category 1","courses":["85-110"]},
            {"id":"scs:1A","college":"SCS","category":"Category 1A","courses":["85-110"]}
        ]});
        let categories = apply_source(&mut courses, &fixture.to_string()).unwrap();
        assert!(
            categories
                .iter()
                .any(|category| category["id"] == "scs:writing")
        );
        assert!(courses[0]["gened_tags"].as_array().unwrap().len() >= 2);
        assert_eq!(courses[1]["gened_tags"], json!(["scs:writing"]));
        assert_eq!(courses[2]["gened_tags"], json!([]));
        for category in categories {
            assert!(
                category["source_url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://")
            );
            assert!(
                category["courses"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|code| { courses.iter().any(|course| course["code"] == *code) })
            );
        }
    }
}
