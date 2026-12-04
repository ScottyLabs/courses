//! Programs pipeline that fans out from the catalog's flat program list into every published audit version per program, then fetches each audit and writes a trimmed `<catalog_id>/<audit_id>.json` per (program, audit).
//! The test-apply audit path sidesteps Stellic's plan and major caps and returns the full requirement tree for any reachable audit in one call.
//!
//! The build-tasks pass parallelizes over programs because `getauditversions` is cheap and mostly IO-bound; the save pass parallelizes over audits because `getauditinfo` is heavy server-side and benefits from pipelining.

use anyhow::{Context, Result, ensure};
use rayon::prelude::*;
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

pub fn save_audit(stellic: &Stellic, dir: &Path, task: &Task, incremental: bool) -> Result<()> {
    if incremental
        && dir
            .join(task.program_id.to_string())
            .join(format!("{}.json", task.audit_id))
            .exists()
    {
        return Ok(());
    }

    let resp = stellic.get_audit_data(task.audit_id)?;

    let wrapped = wrap_audit(&resp, task)?;

    let prog_dir = dir.join(task.program_id.to_string());
    fs::create_dir_all(&prog_dir)?;

    fs::write(
        prog_dir.join(format!("{}.json", task.audit_id)),
        serde_json::to_string(&wrapped)?,
    )?;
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
