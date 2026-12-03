//! HTTP client for CMU's Stellic deployment, a browser-only app behind
//! Shibboleth that needs a pasted `Cookie:` header plus CSRF header on every request and strips an XSSI prefix off every JSON response before parsing.
//! The endpoints it wraps are the ones the scraper actually uses (`getstudentprofile`, `getcourseinfo`, `getcoursesections`, `getprograms`,
//! `getauditversions`, `getauditinfo`, `course_prereqs`).
//!
//! First-run auth goes through `login`, which verifies the cookie by fetching the profile and stashes it for reuse; there is no refresh flow, so a stale cookie re-prompts.

use anyhow::Result;
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;
use tracing::warn;

const BASE: &str = "https://academicaudit.andrew.cmu.edu";

const TIMEOUT_GLOBAL: Duration = Duration::from_secs(180);
const TIMEOUT_PER_CALL: Duration = Duration::from_secs(180);
const TIMEOUT_RECV_RESPONSE: Duration = Duration::from_secs(90);
const TIMEOUT_RECV_BODY: Duration = Duration::from_secs(90);
const MAX_ATTEMPTS: u32 = 5;

#[derive(Debug, Deserialize)]
pub struct TermJoined {
    pub semester: u8,
    pub year: u32,
}

#[derive(Debug, Deserialize)]
struct Profile {
    username: String,
    default_plan_id: String,
    term_joined: TermJoined,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Program {
    pub id: u32,
    pub name: String,
    #[serde(rename = "type")]
    #[allow(dead_code)]
    pub program_type: u8,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AuditVersion {
    pub id: u32,
    pub requirement: u64,
    pub name: String,
}

#[derive(Deserialize)]
struct ProgramsResp {
    programs: Vec<Program>,
}

#[derive(Deserialize)]
struct AuditVersionsResp {
    audits: Vec<AuditVersion>,
}

pub struct Stellic {
    agent: ureq::Agent,
    cookie: String,
    csrf: String,
    pub username: String,
    pub plan_id: String,
    out_dir: PathBuf,
}

impl Stellic {
    /// Authenticate against Stellic and return a client whose `out_dir` is `<export_root>/<username>/courses_history`. The caller derives sibling dirs (`programs`, `syllabi`) from the same `<export_root>/<username>`.
    pub fn login(
        cookie: Option<String>,
        export_root: &std::path::Path,
        concurrency: usize,
    ) -> Result<(Self, TermJoined)> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(TIMEOUT_GLOBAL))
            .timeout_per_call(Some(TIMEOUT_PER_CALL))
            .timeout_recv_response(Some(TIMEOUT_RECV_RESPONSE))
            .timeout_recv_body(Some(TIMEOUT_RECV_BODY))
            .max_idle_connections(concurrency)
            .max_idle_connections_per_host(concurrency)
            .build()
            .into();

        let mut cookie = cookie;
        loop {
            let c = match cookie.take() {
                Some(c) => c,
                None => obtain_cookie()?,
            };

            let Some(csrf) = c
                .split(';')
                .find_map(|p| p.trim().strip_prefix("csrftoken="))
                .map(str::to_string)
            else {
                warn!("cookie missing csrftoken; re-prompting");
                continue;
            };

            let body = agent
                .post(&format!("{BASE}/planner/getstudentprofile/"))
                .header("Cookie", &c)
                .header("X-CSRFToken", &csrf)
                .header("X-Requested-With", "XMLHttpRequest")
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Origin", BASE)
                .header("Referer", &format!("{BASE}/app/home"))
                .send("")?
                .into_body()
                .read_to_string()?;

            if !body.starts_with(")]}'") {
                warn!("auth response was not JSON (cookie expired or incomplete); re-prompting");
                continue;
            }

            let Profile {
                username,
                default_plan_id,
                term_joined,
            } = serde_json::from_str(strip_xssi(&body))?;

            let out_dir = export_root.join(&username).join("courses_history");

            return Ok((
                Self {
                    agent,
                    cookie: c,
                    csrf,
                    username,
                    plan_id: default_plan_id,
                    out_dir,
                },
                term_joined,
            ));
        }
    }

    fn get(&self, url: &str) -> Result<String> {
        let response = retry(|| {
            self.agent
                .get(url)
                .header("Cookie", &self.cookie)
                .header("X-CSRFToken", &self.csrf)
                .header("X-Requested-With", "XMLHttpRequest")
                .header("Referer", &format!("{BASE}/app/courses"))
                .call()
        })?;

        Ok(response.into_body().read_to_string()?)
    }

    fn post_json(&self, url: &str, body: &str) -> Result<String> {
        let response = retry(|| {
            self.agent
                .post(url)
                .header("Cookie", &self.cookie)
                .header("X-CSRFToken", &self.csrf)
                .header("X-Requested-With", "XMLHttpRequest")
                .header("Content-Type", "application/json")
                .header("Origin", BASE)
                .header("Referer", &format!("{BASE}/app/home"))
                .send(body)
        })?;

        Ok(response.into_body().read_to_string()?)
    }

    pub fn get_programs(&self) -> Result<Vec<Program>> {
        let body = self.get(&format!("{BASE}/catalog/getprograms/?campus_id=1"))?;

        let resp: ProgramsResp = serde_json::from_str(strip_xssi(&body))?;
        Ok(resp.programs)
    }

    pub fn get_audit_versions(&self, program_id: u32) -> Result<Vec<AuditVersion>> {
        let body = self.get(&format!(
            "{BASE}/planner/getauditversions/?program={program_id}&status=published"
        ))?;

        let resp: AuditVersionsResp = serde_json::from_str(strip_xssi(&body))?;
        Ok(resp.audits)
    }

    pub fn get_audit_data(&self, audit_id: u32) -> Result<serde_json::Value> {
        let body_obj = serde_json::json!({
            "student_username": self.username,
            "audit": audit_id,
            "default_audit_version": {"id": audit_id},
            "official": true,
        });

        let body = self.post_json(
            &format!("{BASE}/planner/getauditinfo/"),
            &body_obj.to_string(),
        )?;

        Ok(serde_json::from_str(strip_xssi(&body))?)
    }

    fn write_course(&self, course: &str, file: &str, contents: &str) -> Result<()> {
        let dir = self.out_dir.join(course.replace('-', ""));
        fs::create_dir_all(&dir)?;

        fs::write(dir.join(file), contents)?;
        Ok(())
    }

    pub fn save_info(&self, course: &str, incremental: bool) -> Result<()> {
        let cached = self.out_dir.join(course.replace('-', "")).join("info.json");
        let mut json: serde_json::Value = if incremental && cached.exists() {
            serde_json::from_str(&fs::read_to_string(cached)?)?
        } else {
            let body = self.get(&format!(
                "{BASE}/catalog/getcourseinfo/?campus_id=1&course_code={course}&physical_year=2026"
            ))?;
            serde_json::from_str(strip_xssi(&body))?
        };
        if json.get("success").and_then(|s| s.as_bool()) == Some(false) {
            return Ok(());
        }
        if incremental && crate::prerequisites::is_current(&json) {
            return Ok(());
        }
        // The current prerequisite engine no longer populates getcourseinfo.prereqs.
        // Omit plan/student parameters so the response contains academic rules only.
        let body = self.get(&format!(
            "{BASE}/planner/course_prereqs/?course_code={course}"
        ))?;
        let response: serde_json::Value = serde_json::from_str(strip_xssi(&body))?;
        crate::prerequisites::merge(&mut json, &response)?;

        if let Some(obj) = json.as_object_mut() {
            // This is personal information
            obj.remove("student_context");
            obj.remove("enrollment_action_windows");
            obj.remove("alerts");
        }

        self.write_course(course, "info.json", &serde_json::to_string(&json)?)
    }

    pub fn save_sections(
        &self,
        course: &str,
        lyear: i32,
        sem_id: u8,
        incremental: bool,
        expected_year: Option<u32>,
    ) -> Result<()> {
        if incremental
            && self
                .out_dir
                .join(course.replace('-', ""))
                .join(format!("ly{lyear}_sm{sem_id}.json"))
                .exists()
        {
            return Ok(());
        }

        let body = self.get(&format!(
            "{BASE}/planner/getcoursesections/?campus_id=1&course_code={course}&physical_year=2026&plan_id={}&sem_id={sem_id}&year={lyear}",
            self.plan_id
        ))?;

        let mut json: serde_json::Value = serde_json::from_str(strip_xssi(&body))?;
        let nonempty = json
            .get("data_list")
            .and_then(|d| d.as_array())
            .is_some_and(|a| !a.is_empty());
        if !nonempty {
            return Ok(());
        }

        // A successful HTTP response can still be for a different plan term.
        // Do not publish stale sections as the explicitly requested semester.
        if let Some(year) = expected_year {
            for entry in json["data_list"].as_array().into_iter().flatten() {
                for group in entry["section_groups"].as_array().into_iter().flatten() {
                    for section in group["sections"].as_array().into_iter().flatten() {
                        if let Some(date) = section["start_date"].as_str() {
                            let parts: Vec<_> = date.split('-').collect();
                            let actual_year = parts.first().and_then(|v| v.parse::<u32>().ok());
                            let month =
                                parts.get(1).and_then(|v| v.parse::<u8>().ok()).unwrap_or(0);
                            let actual_sem = match month {
                                1..=4 => 2,
                                5..=7 => 3,
                                8..=12 => 1,
                                _ => 0,
                            };
                            anyhow::ensure!(
                                actual_year == Some(year) && actual_sem == sem_id,
                                "section dates do not match requested term for {course}"
                            );
                        }
                    }
                }
            }
        }

        if let Some(arr) = json.get_mut("data_list").and_then(|d| d.as_array_mut()) {
            for entry in arr {
                if let Some(obj) = entry.as_object_mut() {
                    obj.remove("current");
                    if let Some(course) = obj.get_mut("course").and_then(|c| c.as_object_mut()) {
                        // This is personal information
                        course.remove("is_registered");
                        course.remove("registration_status");
                        course.remove("semester");
                        course.remove("year");
                        course.remove("start_usem");
                        course.remove("sub_semester");
                    }
                }
            }
        }

        self.write_course(
            course,
            &format!("ly{lyear}_sm{sem_id}.json"),
            &serde_json::to_string(&json)?,
        )
    }
}

fn retry<R, F>(mut call: F) -> Result<R>
where
    F: FnMut() -> std::result::Result<R, ureq::Error>,
{
    let mut attempt: u32 = 0;
    loop {
        match call() {
            Ok(r) => return Ok(r),
            Err(e) => {
                if matches!(&e, ureq::Error::StatusCode(c) if (400..500).contains(c)) {
                    return Err(e.into());
                }

                attempt += 1;
                if attempt >= MAX_ATTEMPTS {
                    return Err(e.into());
                }

                let delay_ms = (200u64 << attempt.min(5)).min(5000);
                std::thread::sleep(Duration::from_millis(delay_ms));
            }
        }
    }
}

fn strip_xssi(body: &str) -> &str {
    body.split_once('\n').map(|(_, r)| r).unwrap_or(body)
}

fn obtain_cookie() -> Result<String> {
    eprintln!(
        "\nAuthenticate at https://academicaudit.andrew.cmu.edu, then open the\n\
         DevTools Network tab, click the request to\n\
         https://academicaudit.andrew.cmu.edu/planner/getstudentprofile/,\n\
         copy the entire 'Cookie' request header value, and paste it below.\n"
    );

    eprint!("> ");
    std::io::stderr().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;

    let cookie = line.trim().to_string();
    if cookie.is_empty() {
        anyhow::bail!("empty cookie");
    }
    Ok(cookie)
}

#[cfg(test)]
mod prerequisite_tests {
    use super::*;

    #[test]
    #[ignore = "requires a live Stellic cookie file and a temporary export root"]
    fn live_prerequisite_collection() {
        let cookie_path = std::env::var("STELLIC_TEST_COOKIE_FILE").unwrap();
        let export_root = PathBuf::from(std::env::var("STELLIC_TEST_EXPORT_ROOT").unwrap());
        let cookie = fs::read_to_string(cookie_path).unwrap();
        let (stellic, _) = Stellic::login(Some(cookie.trim().into()), &export_root, 1).unwrap();
        for code in ["15-112", "15-122", "21-127"] {
            stellic.save_info(code, false).unwrap();
            let path = stellic
                .out_dir
                .join(code.replace('-', ""))
                .join("info.json");
            let mut course: serde_json::Value =
                serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
            assert!(crate::prerequisites::is_current(&course));
            assert!(course.get("student_context").is_none());
            if code == "15-122" {
                assert!(
                    course["prereqs"]["course_codes"]
                        .as_array()
                        .unwrap()
                        .contains(&serde_json::json!("15-112"))
                );
                // Simulate a pre-upgrade export and verify incremental backfill.
                course["prereqs"].as_object_mut().unwrap().remove("source");
                fs::write(&path, course.to_string()).unwrap();
                stellic.save_info(code, true).unwrap();
                let course: serde_json::Value =
                    serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
                assert!(crate::prerequisites::is_current(&course));
            }
        }
    }
}
