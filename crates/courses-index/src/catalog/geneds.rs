//! Public approved-course mappings, independent of Stellic scheduling flags.
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
struct Source {
    source_url: String,
    retrieved_at: String,
    source_sha256: String,
    categories: Vec<Category>,
}

#[derive(Deserialize)]
struct Category {
    id: String,
    college: String,
    category: String,
    courses: BTreeSet<String>,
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
        ensure!(ids.insert(category.id.clone()), "duplicate GenEd category");
        ensure!(
            !category.id.is_empty()
                && !category.college.is_empty()
                && !category.category.is_empty()
                && !category.courses.is_empty(),
            "empty GenEd category"
        );
        let matched: Vec<_> = category.courses.intersection(&known).cloned().collect();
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
        categories.push(json!({
            "id": category.id,
            "name": format!("{}: {}", category.college, category.category),
            "college": category.college, "category": category.category,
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
    fn approved_lists_replace_scheduling_flags_and_preserve_multiple_memberships() {
        let mut courses = vec![
            json!({"code":"85-110", "gened_tags":["specific_sem"]}),
            json!({"code":"76-101"}),
            json!({"code":"15-112", "gened_tags":["intermittent"]}),
        ];
        let categories = apply(&mut courses).unwrap();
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
