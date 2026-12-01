//! Import CMU-hosted syllabus links, retaining their original term and section.
use std::{collections::BTreeMap, fs, path::Path};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use walkdir::WalkDir;

#[derive(Deserialize)]
struct Link {
    #[serde(default)]
    course_code: Option<String>,
    term: String,
    #[serde(default)]
    section: Option<String>,
    url: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    source_id: Option<u64>,
}

pub(super) fn load(source: &Path, courses: &mut [Value]) -> Result<Vec<Value>> {
    let root = source.join("syllabi");
    if !root.exists() {
        return Ok(Vec::new());
    }
    type LinkKey = (String, Option<String>, String);
    let mut links = BTreeMap::<Option<String>, BTreeMap<LinkKey, Value>>::new();
    for entry in WalkDir::new(&root)
        .min_depth(3)
        .max_depth(3)
        .sort_by_file_name()
    {
        let entry = entry?;
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let link: Link = match path.extension().and_then(|ext| ext.to_str()) {
            Some("json") => serde_json::from_slice(&fs::read(path)?)
                .with_context(|| format!("reading syllabus link {}", path.display()))?,
            // Older Page scrapes already saved direct Canvas URLs as text files.
            Some("url") => {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .context("Invalid syllabus filename")?;
                let (number, section) = stem.split_once('-').unwrap_or((stem, ""));
                ensure!(
                    number.len() == 5 && number.bytes().all(|b| b.is_ascii_digit()),
                    "Invalid syllabus course number"
                );
                Link {
                    course_code: Some(format!("{}-{}", &number[..2], &number[2..])),
                    term: path
                        .parent()
                        .and_then(Path::parent)
                        .and_then(Path::file_name)
                        .and_then(|s| s.to_str())
                        .context("Missing syllabus term")?
                        .into(),
                    section: (!section.is_empty()).then(|| section.to_string()),
                    url: fs::read_to_string(path)?.trim().into(),
                    kind: "page".into(),
                    title: stem.into(),
                    source_id: None,
                }
            }
            _ => continue, // Never turn local PDFs into nonexistent CDN links.
        };
        ensure!(
            link.url.starts_with("https://canvas.cmu.edu/"),
            "Syllabus must link to CMU Canvas: {}",
            path.display()
        );
        let bytes = link.term.as_bytes();
        ensure!(
            bytes.len() == 3
                && matches!(bytes[0], b'F' | b'S' | b'M' | b'N')
                && bytes[1..].iter().all(u8::is_ascii_digit),
            "Invalid syllabus term"
        );
        // Preserve the registry's summer-II label while matching the catalog's summer term.
        let term_id = if bytes[0] == b'N' {
            format!("M{}", &link.term[1..])
        } else {
            link.term.clone()
        };
        let record = json!({"course_code": link.course_code, "term_id": term_id, "term": link.term, "section": link.section, "url": link.url, "kind": link.kind, "title": link.title, "source_id": link.source_id});
        links
            .entry(link.course_code)
            .or_default()
            .insert((link.term, link.section, link.url), record);
    }
    let all = links
        .values()
        .flat_map(|links| links.values().cloned())
        .collect();
    for course in courses {
        let Some(links) = course["code"]
            .as_str()
            .and_then(|code| links.remove(&Some(code.to_string())))
        else {
            continue;
        };
        let mut records: Vec<_> = links.into_values().collect();
        records.sort_by_key(|link| {
            let term = link["term_id"].as_str().unwrap();
            let season = match term.as_bytes()[0] {
                b'F' => 3,
                b'M' => 2,
                _ => 1,
            };
            std::cmp::Reverse((term[1..].parse::<u8>().unwrap(), season))
        });
        for link in &records {
            let term = &link["term_id"];
            let terms = course["offered_terms"]
                .as_array_mut()
                .context("Missing offered terms")?;
            if !terms.contains(term) {
                terms.push(term.clone());
            }
        }
        course["syllabi"] = json!(records);
    }
    for code in links.keys() {
        tracing::warn!(
            ?code,
            "Syllabus links preserved without matching course metadata"
        );
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_survive_member_exports_and_match_only_their_term_and_section() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("exported");
        let course = source.join("student/courses_history/15112");
        fs::create_dir_all(&course).unwrap();
        fs::write(
            course.join("info.json"),
            json!({"code":"15-112","name":"Programming", "units":12, "offerings":[]}).to_string(),
        )
        .unwrap();
        for year in [2025, 2026] {
            fs::write(course.join(format!("ly{year}_sm1.json")), json!({"data_list":[{"course":{"code":"15-112"},"section_groups":[{"group_name":"Lecture","sections":[{"id":format!("{year}-A"),"name":"A","start_date":format!("{year}-08-25"),"timings":[],"instructors":[]}]}]}]}).to_string()).unwrap();
        }
        for (index, term, section) in [
            (1, "F25", "A"),
            (2, "F26", "A"),
            (3, "F26", "B"),
            (4, "N25", "A"),
            (6, "F26", "A"),
        ] {
            let root = source.join("syllabi").join(term).join("CS");
            fs::create_dir_all(&root).unwrap();
            let record = json!({"course_code":"15-112","term":term,"section":section,"kind":"file", "url":format!("https://canvas.cmu.edu/files/{index}/download?verifier=member-only")});
            fs::write(
                root.join(format!("15112-{section}--{index}.json")),
                record.to_string(),
            )
            .unwrap();
            // Duplicated registry entries must not duplicate the same link.
            fs::write(
                root.join(format!("duplicate-{index}.json")),
                record.to_string(),
            )
            .unwrap();
        }
        fs::write(
            source.join("syllabi/F26/CS/15112-C.url"),
            "https://canvas.cmu.edu/courses/123/pages/syllabus\n",
        )
        .unwrap();
        fs::write(
            source.join("syllabi/F26/CS/15112-D.pdf"),
            b"old document bytes",
        )
        .unwrap();
        fs::write(source.join("syllabi/F26/CS/unknown.json"), json!({"course_code":"99-999","term":"F26","section":"A","url":"https://canvas.cmu.edu/files/999/download"}).to_string()).unwrap();
        let output = dir.path().join("catalog");
        crate::catalog::build(&source, &output).unwrap();
        for name in ["member.sqlite", "member-browser.sqlite"] {
            let db = rusqlite::Connection::open(output.join(name)).unwrap();
            assert_eq!(
                db.query_row("SELECT count(*) FROM catalog_syllabi", [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                7
            );
            let get = |term: &str| -> Value {
                let payload: String = db.query_row("SELECT payload_json FROM catalog_courses WHERE code='15-112' AND term_id=?", [term], |row| row.get(0)).unwrap();
                serde_json::from_str(&payload).unwrap()
            };
            assert_eq!(get("")["syllabi"].as_array().unwrap().len(), 6);
            let latest = get("F26");
            assert_eq!(latest["syllabi"].as_array().unwrap().len(), 4);
            assert_eq!(
                latest["sections"][0]["syllabi"].as_array().unwrap().len(),
                2
            );
            assert!(
                latest["sections"][0]["syllabi"][0]["url"]
                    .as_str()
                    .unwrap()
                    .contains("/2/download")
            );
            assert_eq!(get("F25")["syllabi"][0]["term_id"], "F25");
            assert_eq!(get("M25")["syllabi"][0]["term"], "N25");
        }
        for name in ["public.sqlite", "public-browser.sqlite"] {
            let bytes = fs::read(output.join(name)).unwrap();
            assert!(
                !bytes
                    .windows(b"canvas.cmu.edu".len())
                    .any(|window| window == b"canvas.cmu.edu")
            );
        }
        let report: Value =
            serde_json::from_slice(&fs::read(output.join("report.json")).unwrap()).unwrap();
        assert_eq!(report["syllabus_links"], 7);
        let before = fs::read(output.join("member.sqlite")).unwrap();
        fs::write(source.join("syllabi/F26/CS/bad.json"), json!({"course_code":"15-112","term":"F26","section":"A","url":"https://other.example/file.pdf"}).to_string()).unwrap();
        assert!(crate::catalog::build(&source, &output).is_err());
        assert_eq!(before, fs::read(output.join("member.sqlite")).unwrap());
    }
}
