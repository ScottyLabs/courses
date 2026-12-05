//! Display metadata only: original requirement IDs, applicability, and course memberships stay intact.
use regex::RegexBuilder;
use serde_json::{Value, json};
use std::sync::LazyLock;

static CONFIG: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../sites/web/src/lib/data/gened-navigation.json"
    ))
    .unwrap()
});
static CLEANUP: LazyLock<Vec<regex::Regex>> = LazyLock::new(|| {
    CONFIG["cleanupPatterns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pattern| {
            RegexBuilder::new(pattern.as_str().unwrap())
                .case_insensitive(true)
                .build()
                .unwrap()
        })
        .collect()
});
fn short_label(value: &str) -> String {
    let mut label = value.to_owned();
    for pattern in CLEANUP.iter() {
        label = pattern.replace_all(&label, "").into_owned();
    }
    label = label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_matches([' ', '-'])
        .to_owned();
    CONFIG["aliases"]
        .get(&label)
        .and_then(Value::as_str)
        .unwrap_or(&label)
        .to_owned()
}
pub(super) fn navigation(curriculum: &str, category: &str) -> Value {
    let mut result = CONFIG["curricula"].get(curriculum).cloned().unwrap_or_else(|| json!({
        "programs": [], "cohortKey": format!("original:{curriculum}"), "cohortLabel": if curriculum.is_empty() { "Approved course list" } else { curriculum },
        "cohortStart": 0, "cohortKind": "unspecified"
    }));
    let path: Vec<_> = category
        .split(" / ")
        .map(short_label)
        .filter(|part| !part.is_empty())
        .collect();
    let label = path.last().map(String::as_str).unwrap_or(category);
    if result["programs"].as_array().is_some_and(Vec::is_empty) && curriculum.contains("SCS") {
        let scope = regex::Regex::new(r"\([^)]*\)")
            .unwrap()
            .find_iter(category)
            .map(|item| item.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        result["programs"] = json!(
            CONFIG["programCodes"]
                .as_object()
                .unwrap()
                .iter()
                .filter_map(|(code, label)| {
                    regex::Regex::new(&format!(r"\b{code}\b"))
                        .unwrap()
                        .is_match(&scope)
                        .then_some(label)
                })
                .collect::<Vec<_>>()
        );
    }
    result["requirementLabel"] = json!(label);
    result["requirementPath"] = json!(path);
    result["version"] = json!(1);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scs_category_program_scopes_are_retained_in_shared_curricula() {
        let bio = navigation(
            "EY2023+ SCS - General Education",
            "Science / Science (CB) / Lab Requirement",
        );
        assert_eq!(bio["programs"], json!(["Computational Biology"]));
        let cs = navigation(
            "EY2023+ SCS - General Education",
            "Science / Science (CS, AI, HCI, ROB) / Lab Requirement",
        );
        assert!(
            cs["programs"]
                .as_array()
                .unwrap()
                .contains(&json!("Robotics"))
        );
        assert!(
            !cs["programs"]
                .as_array()
                .unwrap()
                .contains(&json!("Computational Biology"))
        );
    }
    #[test]
    fn entry_years_catalog_years_and_program_scopes_remain_distinct() {
        let entry = navigation(
            "EY2018 - SCS General Education Requirements (CS)",
            "General Education / Writing",
        );
        let catalog = navigation("SCS General Education Requirements (2017)", "Writing");
        assert_eq!(entry["programs"], json!(["Computer Science"]));
        assert_eq!(entry["cohortKind"], "entry");
        assert_eq!(catalog["cohortKind"], "catalog");
        assert_eq!(entry["requirementLabel"], "Writing");
    }
    #[test]
    fn shared_requirements_and_unknown_curricula_do_not_invent_programs() {
        let shared = navigation(
            "EY2023+ SCS - General Education",
            "General Education / Science / Lab Requirement",
        );
        assert_eq!(shared["programs"], json!([]));
        assert_eq!(shared["requirementPath"], json!(["Science", "Lab"]));
        assert_eq!(shared["cohortLabel"], "Entered 2023 or later");
        let unknown = navigation("New program", "A / B");
        assert_eq!(unknown["cohortLabel"], "New program");
        assert_eq!(unknown["cohortKind"], "unspecified");
    }
}
