//! Programs pipeline that fans out from the catalog's flat program list into every published audit version per program, then fetches each audit and writes a trimmed `<catalog_id>/<audit_id>.json` per (program, audit).
//! The test-apply audit path sidesteps Stellic's plan and major caps and returns the full requirement tree for any reachable audit in one call.
//!
//! The build-tasks pass parallelizes over programs because `getauditversions` is cheap and mostly IO-bound; the save pass parallelizes over audits because `getauditinfo` is heavy server-side and benefits from pipelining.

use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::info;

use crate::stellic::{Program, Stellic};

#[derive(Debug)]
pub struct Task {
    pub program_id: u32,
    pub program_name: String,
    pub program_type: u8,
    pub audit_id: u32,
    pub audit_name: String,
    pub requirement: u64,
}

pub fn build_tasks(stellic: &Stellic, programs: &[Program]) -> Result<Vec<Task>> {
    let done = AtomicUsize::new(0);
    let total = programs.len();

    let tasks: Vec<Vec<Task>> = programs
        .par_iter()
        .map(|p| -> Result<Vec<Task>> {
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(200) {
                info!(done = n, total, "audit version discovery");
            }

            Ok(stellic
                .get_audit_versions(p.id)
                .with_context(|| format!("audit versions for program {} ({})", p.id, p.name))?
                .into_iter()
                .map(|av| Task {
                    program_id: p.id,
                    program_name: p.name.clone(),
                    program_type: p.program_type,
                    audit_id: av.id,
                    audit_name: av.name,
                    requirement: av.requirement,
                })
                .collect())
        })
        .collect::<Result<_>>()?;
    Ok(tasks.into_iter().flatten().collect())
}

pub fn inventory(programs: &[Program], tasks: &[Task]) -> Vec<serde_json::Value> {
    let mut versions = BTreeMap::<u32, Vec<u32>>::new();
    for task in tasks {
        versions
            .entry(task.program_id)
            .or_default()
            .push(task.audit_id);
    }
    programs
        .iter()
        .map(|p| {
            serde_json::json!({
                "id": p.id, "name": p.name, "type": p.program_type,
                "audit_ids": versions.remove(&p.id).unwrap_or_default(),
            })
        })
        .collect()
}

fn reusable(row: &serde_json::Value, task: &Task) -> bool {
    row["catalog_id"] == task.program_id
        && row["audit_id"] == task.audit_id
        && row["requirement_id"] == task.requirement
        && row["tree"]["id"] == task.requirement
        && row["tree"]["choices"].is_array()
        && row["tree"]["constraints"].is_array()
}

pub fn save_audit(stellic: &Stellic, dir: &Path, task: &Task, incremental: bool) -> Result<()> {
    let prog_dir = dir.join(task.program_id.to_string());
    let path = prog_dir.join(format!("{}.json", task.audit_id));
    if incremental
        && let Ok(bytes) = fs::read(&path)
        && let Ok(cached) = serde_json::from_slice(&bytes)
        && reusable(&cached, task)
    {
        return Ok(());
    }

    let resp = stellic.get_audit_data(task.audit_id)?;

    let wrapped = wrap_audit(&resp, task)?;

    fs::create_dir_all(&prog_dir)?;
    let temporary = path.with_extension("partial");
    fs::write(&temporary, serde_json::to_vec(&wrapped)?)?;
    fs::rename(temporary, path)?;
    Ok(())
}

fn wrap_audit(resp: &serde_json::Value, task: &Task) -> Result<serde_json::Value> {
    ensure!(
        resp.get("success").and_then(|s| s.as_bool()) != Some(false),
        "audit request rejected"
    );
    let programs = resp
        .get("req_tree")
        .and_then(|t| t.get("programs"))
        .and_then(|p| p.as_array())
        .context("audit response missing requirement programs")?;
    let matching = programs
        .iter()
        .find(|p| p.get("id").and_then(|i| i.as_u64()) == Some(task.requirement))
        .context("audit response missing requested audit version")?;

    let mut matching = matching.clone();
    if let Some(obj) = matching.as_object_mut() {
        obj.remove("uid");
    }

    let mut filtered_ucpm = serde_json::Map::new();
    if let Some(ucpm) = resp
        .get("unique_course_parents_mapping")
        .and_then(|v| v.as_object())
    {
        let target = task.requirement.to_string();
        for (course_req_id, mapping) in ucpm {
            if let Some(padded) = mapping.get(&target) {
                filtered_ucpm.insert(
                    course_req_id.clone(),
                    serde_json::json!({ &target: padded }),
                );
            }
        }
    }

    let program_reqs = resp
        .get("program_reqs")
        .and_then(|v| v.as_object())
        .and_then(|m| m.get(&task.requirement.to_string()).cloned());

    Ok(serde_json::json!({
        "catalog_id": task.program_id,
        "program_name": task.program_name,
        "program_type": task.program_type,
        "audit_id": task.audit_id,
        "audit_name": task.audit_name,
        "requirement_id": task.requirement,
        "is_combination": resp.get("is_combination"),
        "free_electives_req": resp.get("free_electives_req"),
        "program_reqs": program_reqs,
        "unique_course_parents_mapping": filtered_ucpm,
        "tree": matching,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn task() -> Task {
        Task {
            program_id: 1586,
            program_name: "Dietrich College - General Education".into(),
            program_type: 4,
            audit_id: 10,
            audit_name: "published".into(),
            requirement: 12,
        }
    }

    #[test]
    fn inventory_keeps_multiple_versions_and_programs_with_no_audit() {
        let programs = [1586, 2000].map(|id| Program {
            id,
            name: format!("Degree {id}"),
            program_type: 1,
        });
        let records = inventory(
            &programs,
            &[
                task(),
                Task {
                    audit_id: 22,
                    ..task()
                },
            ],
        );
        assert_eq!(records[0]["audit_ids"], json!([10, 22]));
        assert_eq!(records[1]["audit_ids"], json!([]));
    }

    #[test]
    fn incomplete_or_superseded_versions_are_fetched_again() {
        let mut row = json!({"catalog_id":1586, "audit_id":10, "requirement_id":12, "tree":{"id":12,"constraints":[], "choices":[]}});
        assert!(reusable(&row, &task()));
        row["tree"]["choices"] = json!(null);
        assert!(!reusable(&row, &task()));
        assert!(!reusable(&json!({}), &task()));
    }

    #[test]
    fn failed_and_incomplete_audits_cannot_be_marked_collected() {
        for response in [
            json!({"success": false}),
            json!({"success": true}),
            json!({"req_tree": {"programs": [{"id": 13}]}}),
        ] {
            assert!(wrap_audit(&response, &task()).is_err());
        }
    }

    #[test]
    fn exports_only_the_requested_program_and_its_parent_mapping() {
        let response = json!({
            "req_tree": {"programs": [{"id":12,"uid":"student-id","children":[]}, {"id":13}]},
            "program_reqs": {"12":{"id":1586},"13":{"id":99}},
            "unique_course_parents_mapping": {"20":{"12":[1],"13":[2]},"21":{"13":[3]}}
        });
        let result = wrap_audit(&response, &task()).unwrap();
        assert_eq!(result["tree"], json!({"id":12,"children":[]}));
        assert_eq!(result["program_reqs"], json!({"id":1586}));
        assert_eq!(
            result["unique_course_parents_mapping"],
            json!({"20":{"12":[1]}})
        );
    }
}
