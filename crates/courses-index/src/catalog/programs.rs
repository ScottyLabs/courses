//! Only catalog definitions belong in the member database. Student audit responses can contain unrelated records and per-student progress.
use anyhow::{Context, Result, ensure};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

fn fields(source: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| {
            source
                .get(key)
                .filter(|v| !v.is_null())
                .map(|v| ((*key).to_owned(), v.clone()))
        })
        .collect()
}

fn academic_data(data: &Value) -> Value {
    let mut result = fields(
        data,
        &[
            "is_and",
            "x",
            "units",
            "courses",
            "additional_courses",
            "code_start",
            "code_end",
            "is_atmost",
            "is_exact",
            "is_each",
            "is_units",
            "inverse",
            "grade",
            "grades",
            "start_usem",
            "end_usem",
            "units_per_course",
            "require_all_matching_courses",
            "all_from_different_choice",
            "all_from_same_choice",
            "choice_limit",
            "is_lower_bound",
            "is_upper_bound",
        ],
    );
    if let Some(course) = data["course"].as_object() {
        result.insert("course".into(), json!({
            "code": course.get("code"), "name": course.get("name"), "units": course.get("units"),
        }));
    }
    if let Some(depts) = data["depts"].as_array() {
        result.insert(
            "depts".into(),
            Value::Array(depts.iter().map(|d| json!({"code": d["code"]})).collect()),
        );
    }
    if let Some(sets) = data["conditional_course_sets"].as_array() {
        let mut options = Vec::new();
        for set in sets {
            let mut definition = fields(
                set,
                &["courses", "is_excluded", "code_patterns", "code_ranges"],
            );
            // Keep additional eligibility conditions visible without exporting their context.
            if set.as_object().is_some_and(|obj| {
                obj.iter().any(|(key, v)| {
                    !definition.contains_key(key)
                        && match v {
                            Value::Null | Value::Bool(false) => false,
                            Value::Array(items) => !items.is_empty(),
                            _ => true,
                        }
                })
            }) {
                definition.insert("requires_review".into(), json!(true));
            }
            options.push(Value::Object(definition));
        }
        result.insert("conditional_course_sets".into(), Value::Array(options));
    }
    Value::Object(result)
}

fn definition(node: &Value) -> Result<Value> {
    ensure!(node.is_object(), "Expected a Stellic requirement node");
    let mut result = fields(
        node,
        &[
            "screen_name",
            "original_min_units",
            "is_concentration",
            "default_concentration",
            "is_check",
            "is_uni_req",
            "is_shared",
        ],
    );
    let mut constraints = Vec::new();
    for rule in node["constraints"]
        .as_array()
        .context("Missing Stellic constraints")?
    {
        let mut constraint = fields(rule, &["type", "type_string"]);
        constraint.insert("data".into(), academic_data(&rule["data"]));
        constraints.push(Value::Object(constraint));
    }
    result.insert("constraints".into(), Value::Array(constraints));
    if let Some(children) = node.get("choices") {
        let list = children
            .as_array()
            .context("Invalid Stellic choices")?
            .iter()
            .map(definition)
            .collect::<Result<Vec<_>>>()?;
        result.insert("choices".into(), Value::Array(list));
    }
    Ok(Value::Object(result))
}

pub(super) fn program(row: &Value) -> Result<Value> {
    let catalog = row["catalog_id"].as_u64().context("Missing catalog ID")?;
    let audit = row["audit_id"].as_u64().context("Missing audit ID")?;
    let name = row["program_name"]
        .as_str()
        .context("Missing program name")?;
    let tree = definition(&row["tree"])?;
    ensure!(
        !name.trim().is_empty()
            && (tree["choices"]
                .as_array()
                .is_some_and(|list| !list.is_empty())
                || tree["constraints"]
                    .as_array()
                    .is_some_and(|list| !list.is_empty())),
        "Empty audit {catalog}:{audit}"
    );
    Ok(json!({
        "id": format!("{catalog}:{audit}"), "name": name, "audit_name": row["audit_name"],
        "program_type": row["program_type"], "tree": tree, "source": "Stellic export",
        "retrieved_at": null,
    }))
}

pub(super) fn check_inventory(manifest: &Value, collected: &BTreeSet<String>) -> Result<()> {
    if !manifest["pattern"].is_null()
        || manifest.get("without_published_audit").is_none()
            && manifest["programs"][0]["audit_ids"].is_null()
    {
        // A filtered or legacy discovery log cannot describe a complete catalog.
        return Ok(());
    }
    ensure!(
        manifest["failed"] == 0 && manifest["tasks"] == manifest["completed"],
        "Incomplete Stellic program scrape"
    );
    let mut expected = BTreeSet::new();
    for item in manifest["programs"]
        .as_array()
        .context("Missing program list")?
    {
        let catalog = item["id"].as_u64().context("Missing program ID")?;
        for version in item["audit_ids"]
            .as_array()
            .context("Missing published audit inventory")?
        {
            let audit = version.as_u64().context("Invalid audit ID")?;
            expected.insert(format!("{catalog}:{audit}"));
        }
    }
    ensure!(
        !expected.is_empty() && manifest["tasks"] == expected.len(),
        "Stellic inventory does not match the number of published audits"
    );
    ensure!(
        collected == &expected,
        "Missing or stale Stellic audits. Run an unfiltered scrape in a fresh export directory."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_personal_context_from_nested_degree_requirements() {
        let result = program(&json!({
            "catalog_id": 34, "audit_id": 20, "program_name": "Major", "program_type": 1,
            "tree": {"uid":"private", "constraints": [], "choices": [
                {"screen_name":"Core", "student":"private","constraints":[
                    {"type":"course", "earned_grade":"private", "data":{
                        "course":{"code":"15-112","grade":"private"},"plan":"private"}}
                ]}
            ]}
        }))
        .unwrap();
        assert_eq!(result["id"], "34:20");
        assert_eq!(
            result["tree"]["choices"][0]["constraints"][0]["data"]["course"]["code"],
            "15-112"
        );
        assert!(!result.to_string().contains("private"));
    }

    #[test]
    fn missing_versions_and_failed_scrapes_block_full_imports() {
        let mut source = json!({"programs":[{"id":34,"audit_ids":[20,21]},{"id":35,"audit_ids":[]}],"failed":0,"completed":2,"tasks":2});
        let mut files = BTreeSet::from(["34:20".to_owned()]);
        assert!(check_inventory(&source, &files).is_err());
        files.insert("34:21".into());
        check_inventory(&source, &files).unwrap();
        files.insert("34:22".into());
        assert!(check_inventory(&source, &files).is_err());
        files.remove("34:22");
        source["failed"] = json!(1);
        assert!(check_inventory(&source, &files).is_err());
    }
}
