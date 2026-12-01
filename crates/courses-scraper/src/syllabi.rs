//! Discover Canvas syllabus links without downloading or hosting the documents.
//! Records retain the course, registry term, section and CMU-hosted URL.

use anyhow::{Context, Result};
use rayon::prelude::*;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use tracing::{info, warn};

use crate::canvas::{Canvas, ModuleItem};

#[derive(Debug, Clone)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub term: String,
    pub dept: String,
    pub course_section: String,
    pub item_type: String,
    pub url: String,
}

pub fn build_tasks(canvas: &Canvas) -> Result<Vec<Task>> {
    let term_modules = canvas
        .list_master_modules()
        .context("listing syllabus-registry term modules")?;

    let dept_refs: Vec<(String, String, String)> = term_modules
        .iter()
        .filter(|m| !matches!(m.name.as_str(), "Notice to Users" | "Archive"))
        .flat_map(|m| {
            let term_code = parse_term_code(&m.name).unwrap_or_else(|| m.name.clone());
            m.items.iter().filter_map(move |it| {
                let sis = parse_sis_id(&it.external_url)?;
                let dept_code = sis.rsplit('-').next()?.to_string();
                Some((term_code.clone(), dept_code, sis))
            })
        })
        .collect();
    info!(
        count = dept_refs.len(),
        "discovered (term, dept) sub-courses"
    );

    let done = AtomicUsize::new(0);
    let unavailable = AtomicUsize::new(0);
    let total = dept_refs.len();

    let batches: Result<Vec<Vec<Task>>> = dept_refs
        .par_iter()
        .map(|(term, dept, sis)| {
            let n = done.fetch_add(1, Ordering::Relaxed) + 1;
            if n.is_multiple_of(200) {
                info!(done = n, total, "sub-course discovery");
            }
            let modules = match canvas.list_subcourse_modules(sis) {
                Ok(modules) => modules,
                Err(error) if unavailable_subcourse(&error) => {
                    unavailable.fetch_add(1, Ordering::Relaxed);
                    warn!(%term, %dept, "Canvas registry sub-course returned 404; skipping unavailable entry");
                    return Ok(Vec::new());
                }
                Err(error) => return Err(error).with_context(|| format!("listing syllabus modules for {term}/{dept}")),
            };
            Ok(extract_available(&modules)
                .into_iter()
                .filter_map(|item| {
                    if !matches!(item.item_type.as_str(), "File" | "Page") || item.url.is_empty() {
                        return None;
                    }
                    Some(Task {
                        id: item.id,
                        title: item.title.clone(),
                        term: term.clone(),
                        dept: dept.clone(),
                        course_section: course_section(&item.title)?,
                        item_type: item.item_type.clone(),
                        url: item.url.clone(),
                    })
                })
                .collect())
        })
        .collect();
    let tasks: Vec<Task> = batches?.into_iter().flatten().collect();
    info!(
        links = tasks.len(),
        unavailable_subcourses = unavailable.load(Ordering::Relaxed),
        "syllabus discovery complete"
    );
    Ok(tasks)
}

fn unavailable_subcourse(error: &anyhow::Error) -> bool {
    matches!(
        error.downcast_ref::<ureq::Error>(),
        Some(ureq::Error::StatusCode(404))
    )
}

#[derive(Debug, PartialEq)]
pub enum SaveOutcome {
    Saved,
    Existing,
    Unavailable(u16),
}

pub fn save_task(
    canvas: &Canvas,
    dir: &Path,
    task: &Task,
    incremental: bool,
) -> Result<SaveOutcome> {
    let prog_dir = dir.join(&task.term).join(&task.dept);
    let path = prog_dir.join(format!("{}--{}.json", task.course_section, task.id));
    if incremental && path.is_file() {
        return Ok(SaveOutcome::Existing);
    }
    let url = match task.item_type.as_str() {
        "File" => match canvas.get_file_meta(&task.url) {
            Ok(meta) => meta.url,
            Err(error) => match unavailable_file(&error) {
                Some(status) => return Ok(SaveOutcome::Unavailable(status)),
                None => return Err(error),
            },
        },
        "Page" => task.url.replacen("/api/v1/", "/", 1),
        _ => anyhow::bail!("Unsupported syllabus item type"),
    };
    save_link(&path, task, &url)?;
    Ok(SaveOutcome::Saved)
}

fn unavailable_file(error: &anyhow::Error) -> Option<u16> {
    match error.downcast_ref::<ureq::Error>() {
        Some(ureq::Error::StatusCode(status @ (403 | 404))) => Some(*status),
        _ => None,
    }
}

fn save_link(path: &Path, task: &Task, url: &str) -> Result<()> {
    anyhow::ensure!(
        url.starts_with("https://canvas.cmu.edu/"),
        "Expected a CMU Canvas syllabus URL"
    );
    let parsed = course_and_section(&task.title);
    let code = parsed.as_ref().map(|(code, _)| code);
    let section = parsed
        .as_ref()
        .and_then(|(_, section)| (!section.is_empty()).then_some(section));
    let record = serde_json::json!({
        "course_code": code, "term": task.term, "section": section,
        "department": task.dept, "kind": task.item_type.to_ascii_lowercase(), "url": url,
        "title": task.title, "source_id": task.id,
    });
    fs::create_dir_all(
        path.parent()
            .context("Syllabus record needs a parent directory")?,
    )?;
    fs::write(path, serde_json::to_vec_pretty(&record)?)?;
    Ok(())
}

fn course_and_section(value: &str) -> Option<(String, String)> {
    static CODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let pattern = CODE.get_or_init(|| {
        regex::Regex::new(r"(?:^|[^0-9])([0-9]{2})[- ]?([0-9]{3})(?:$|([^0-9].*))").unwrap()
    });
    let capture = pattern.captures(value)?;
    let code = format!("{}-{}", &capture[1], &capture[2]);
    let tail = capture.get(3).map_or("", |part| part.as_str());
    let token = tail
        .trim_start_matches(['-', '_', ' '])
        .split(|c: char| !c.is_ascii_alphanumeric())
        .next()
        .unwrap_or("");
    // Only a short, explicitly adjacent section label is unambiguous. Descriptive titles still retain the course mapping without inventing a section.
    let section = if !token.is_empty()
        && token.len() <= 3
        && token.as_bytes()[0].is_ascii_uppercase()
        && token.as_bytes()[1..].iter().all(u8::is_ascii_digit)
    {
        token.to_string()
    } else {
        String::new()
    };
    Some((code, section))
}

fn parse_term_code(name: &str) -> Option<String> {
    let open = name.rfind('(')?;
    let close = name.rfind(')')?;
    if close > open + 1 {
        Some(name[open + 1..close].to_string())
    } else {
        None
    }
}

fn parse_sis_id(external_url: &str) -> Option<String> {
    let key = "sis_course_id:";
    let i = external_url.find(key)?;
    let rest = &external_url[i + key.len()..];
    let end = rest
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

fn extract_available(mods: &[crate::canvas::Module]) -> Vec<&ModuleItem> {
    mods.iter()
        .filter(|m| {
            let n = m.name.to_ascii_lowercase();
            n.contains("available syllabi") && !n.contains("unavailable syllabi")
        })
        .flat_map(|m| m.items.iter())
        .collect()
}

fn course_section(title: &str) -> Option<String> {
    let prefix = title.split(':').next()?.trim();
    if prefix.is_empty() {
        return None;
    }

    let safe: String = prefix
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    Some(safe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_missing_registry_entries_are_skippable() {
        for status in [401, 403, 404, 429, 500] {
            let error =
                anyhow::Error::from(ureq::Error::StatusCode(status)).context("Canvas request");
            assert_eq!(unavailable_subcourse(&error), status == 404);
        }
        assert!(!unavailable_subcourse(&anyhow::anyhow!("invalid JSON")));
    }

    #[test]
    fn descriptive_registry_titles_preserve_course_without_guessing_section() {
        for (title, expected) in [
            (
                "49-724_TheElementsofProfessionalPractice_Ayoob_E_docx",
                Some(("49-724", "")),
            ),
            (
                "CMUii_MIIPS_Online_49-600_Syllabus_pdf",
                Some(("49-600", "")),
            ),
            ("49-747_A", Some(("49-747", "A"))),
            ("49702_Business_Fundamentals", Some(("49-702", ""))),
            ("90777-D1", Some(("90-777", "D1"))),
            ("Syllabus_OChem_I-S1-2020_doc", None),
        ] {
            assert_eq!(
                course_and_section(title),
                expected.map(|(code, section)| (code.into(), section.into()))
            );
        }
    }

    #[test]
    fn unavailable_files_do_not_hide_authentication_or_rate_limit_errors() {
        for status in [401, 403, 404, 429, 500] {
            let error = anyhow::Error::from(ureq::Error::StatusCode(status));
            assert_eq!(
                unavailable_file(&error),
                matches!(status, 403 | 404).then_some(status)
            );
        }
    }

    #[test]
    fn saves_only_url_metadata_and_preserves_distinct_items() {
        let root = std::env::temp_dir().join(format!("syllabi-links-{}", std::process::id()));
        let task = Task {
            id: 1,
            title: "15112-A: Programming".into(),
            term: "F26".into(),
            dept: "CS".into(),
            course_section: "15112-A".into(),
            item_type: "File".into(),
            url: String::new(),
        };
        let url = "https://canvas.cmu.edu/files/123/download?download_frd=1&verifier=example";
        let path = root.join("15112-A--1.json");
        save_link(&path, &task, url).unwrap();
        let record: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(record["course_code"], "15-112");
        assert_eq!(record["section"], "A");
        assert_eq!(record["term"], "F26");
        assert_eq!(record["url"], url);
        save_link(
            &root.join("15112-A--2.json"),
            &task,
            "https://canvas.cmu.edu/files/124/download",
        )
        .unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        assert!(save_link(&path, &task, "https://other.example/file.pdf").is_err());
        assert_eq!(
            course_and_section("15-112-A"),
            Some(("15-112".into(), "A".into()))
        );
        fs::remove_dir_all(root).unwrap();
    }
}
