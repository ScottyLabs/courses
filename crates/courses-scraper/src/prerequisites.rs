//! Adapt Stellic's separate prerequisite-rule endpoint to catalog exports.
use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SOURCE: &str = "/planner/course_prereqs/";
const SCHEMA_VERSION: u64 = 1;

/// Older info.json files must be backfilled even in incremental mode.
pub fn is_current(course: &Value) -> bool {
    let p = &course["prereqs"];
    p["source"] == SOURCE
        && p["schema_version"].as_u64() == Some(SCHEMA_VERSION)
        && p["text"].is_string()
        && p["course_codes"].is_array()
        && p.get("tree").is_some()
}

/// Keep only academic rules, excluding per-student results and plan context.
fn rule_tree(node: &Value, codes: &mut BTreeSet<String>) -> Result<Value> {
    let rule = node["rule"]
        .as_object()
        .context("Missing prerequisite rule")?;
    let conditions = rule
        .get("conditions")
        .and_then(Value::as_array)
        .context("Missing prerequisite conditions")?;
    for condition in conditions {
        if condition["kind"] == "course" {
            let code = condition["course"]["code"]
                .as_str()
                .context("Missing prerequisite course code")?;
            codes.insert(code.to_owned());
        }
    }
    let children = node["children"]
        .as_array()
        .context("Missing prerequisite children")?
        .iter()
        .map(|child| rule_tree(child, codes))
        .collect::<Result<Vec<_>>>()?;
    let mut kept = json!({"conditions": conditions});
    for key in ["label", "operator", "required_count"] {
        if let Some(value) = rule.get(key) {
            kept[key] = value.clone();
        }
    }
    Ok(json!({"rule": kept, "children": children}))
}

fn expression(node: &Value) -> String {
    let rule = &node["rule"];
    let mut parts: Vec<String> = rule["conditions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|condition| {
            if condition["kind"] == "course" {
                condition["course"]["code"].as_str().map(str::to_owned)
            } else {
                condition["rule_text"]
                    .as_str()
                    .filter(|text| !text.trim().is_empty())
                    .map(str::to_owned)
            }
        })
        .collect();
    let children: Vec<_> = node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .map(expression)
        .filter(|text| !text.is_empty())
        .collect();
    if !children.is_empty() {
        let any = rule["operator"] == "any";
        let required = rule["required_count"].as_u64().unwrap_or(1);
        let joined = children.join(if any { " or " } else { " and " });
        parts.push(if any && required > 1 {
            format!("At least {required} of ({})", children.join("; "))
        } else if children.len() > 1 {
            format!("({joined})")
        } else {
            joined
        });
    }
    if parts.is_empty() {
        return rule["label"]
            .as_str()
            .filter(|label| *label != "Prerequisites")
            .unwrap_or("")
            .to_owned();
    }
    parts.join(" and ")
}

pub fn merge(course: &mut Value, response: &Value) -> Result<()> {
    ensure!(
        response["success"] == true,
        "Prerequisite request was unsuccessful"
    );
    let raw = response["catalog_text"]
        .as_str()
        .context("Missing prerequisite catalog text")?;
    let tree = response.get("tree").context("Missing prerequisite tree")?;
    let mut codes = BTreeSet::new();
    let tree = if tree.is_null() {
        Value::Null
    } else {
        rule_tree(tree, &mut codes)?
    };
    let text = if !raw.trim().is_empty() {
        if tree.is_null() {
            let re = Regex::new(r"\b\d{2}-\d{3}\b")?;
            codes.extend(re.find_iter(raw).map(|m| m.as_str().to_owned()));
        }
        raw.to_owned()
    } else if tree.is_null() {
        String::new()
    } else {
        expression(&tree)
    };
    // Construct first so an invalid response never replaces a valid cached export.
    course["prereqs"] = json!({
        "source": SOURCE, "schema_version": SCHEMA_VERSION,
        "raw_pre_req": raw, "text": text, "course_codes": codes,
        "tree": tree,
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(code: &str) -> Value {
        json!({
            "rule": {"label": code, "conditions": [
                {"kind": "course", "course": {"code": code}},
                {"kind": "min_grade", "rule_text": "Minimum grade of C"}
            ]},
            "children": [], "result": {"student": "PRIVATE-STUDENT", "satisfied": true}
        })
    }

    #[test]
    fn preserves_alternatives_and_grades_without_student_results() {
        let response = json!({"success": true, "catalog_text": "", "tree": {
            "rule": {"label": "Prerequisites", "operator": "any", "required_count": 1, "conditions": []},
            "result": {"student": "PRIVATE-STUDENT"},
            "children": [leaf("02-120"), leaf("15-112")]
        }});
        let mut course = json!({"prereqs": {"raw_pre_req": "", "req_obj": null}});
        assert!(!is_current(&course));
        merge(&mut course, &response).unwrap();
        assert!(is_current(&course));
        assert_eq!(
            course["prereqs"]["course_codes"],
            json!(["02-120", "15-112"])
        );
        let text = course["prereqs"]["text"].as_str().unwrap();
        assert!(text.contains(" or ") && text.contains("Minimum grade of C"));
        assert_eq!(course["prereqs"]["tree"]["rule"]["operator"], "any");
        assert!(!course.to_string().contains("PRIVATE-STUDENT"));
        assert!(!course.to_string().contains("\"result\""));
    }

    #[test]
    fn preserves_nested_and_and_cardinality_rules_and_deduplicates_codes() {
        let response = json!({"success": true, "catalog_text": "", "tree": {
            "rule": {"operator": "all", "conditions": []},
            "children": [leaf("15-112"), {
                "rule": {"operator": "any", "required_count": 2, "conditions": []},
                "children": [leaf("21-127"), leaf("15-112"), leaf("21-120")]
            }]
        }});
        let mut course = json!({});
        merge(&mut course, &response).unwrap();
        assert_eq!(
            course["prereqs"]["course_codes"],
            json!(["15-112", "21-120", "21-127"])
        );
        let text = course["prereqs"]["text"].as_str().unwrap();
        assert!(text.contains(" and ") && text.contains("At least 2 of"));
    }

    #[test]
    fn explicit_no_prerequisites_is_a_completed_fetch() {
        let mut course = json!({});
        merge(
            &mut course,
            &json!({"success": true, "catalog_text": "", "tree": null}),
        )
        .unwrap();
        assert!(is_current(&course));
        assert_eq!(course["prereqs"]["text"], "");
        assert_eq!(course["prereqs"]["course_codes"], json!([]));
    }

    #[test]
    fn catalog_text_is_preserved_and_can_supply_legacy_edges() {
        let mut course = json!({});
        merge(
            &mut course,
            &json!({"success": true, "catalog_text": "15-112 or 02-120", "tree": null}),
        )
        .unwrap();
        assert_eq!(course["prereqs"]["text"], "15-112 or 02-120");
        assert_eq!(
            course["prereqs"]["course_codes"],
            json!(["02-120", "15-112"])
        );
    }

    #[test]
    fn failures_and_changed_response_shapes_leave_cached_data_untouched() {
        for response in [
            json!({"success": false}),
            json!({"success": true}),
            json!({"success": true, "catalog_text": "", "tree": {}}),
            json!({"success": true, "catalog_text": "", "tree": {
                "rule": {"conditions": [{"kind": "course", "course": {}}]}, "children": []
            }}),
        ] {
            let mut course = json!({"prereqs": {"text": "15-112"}});
            let before = course.clone();
            assert!(merge(&mut course, &response).is_err());
            assert_eq!(course, before);
        }
    }
}
