# Scraping

Run from the repository root inside `collar dev shell`.

## Courses and sections

Sign in to Stellic and save the Cookie request-header value in `data/private/stellic-cookie.txt`. Keep the cookie out of Git and chat. `COOKIE_HEADER` or the interactive prompt also work.

!!! warning "Known bug: interactive Stellic cookie input"

```
Pasting the entire Cookie header into the interactive stdin prompt can break input. Copy only the portion before `OptanonConsent`, excluding that cookie and everything after it. Prefer `--cookie-file data/private/stellic-cookie.txt` to avoid the interactive paste issue. Keep the cookie file out of Git.
```

```sh
RUSTC_WRAPPER= cargo run --release -p courses-scraper -- \
  --mode courses --concurrency 12 --cookie-file data/private/stellic-cookie.txt
```

`--concurrency 12` uses a pool of up to 12 worker threads and bounds concurrent requests; it does not reserve 12 physical CPU cores. Reduce it if Stellic rate-limits requests.

Output goes to `exported/<AndrewID>/courses_history/`. `--export-root PATH` changes the root. Course discovery uses `data/fces.csv` and the public Schedule of Classes.

- Add `--incremental` to skip existing section files and course info whose prerequisites were already fetched with the current format. Older course info is backfilled with prerequisite rules instead of being skipped.
- Add `--term S27` to refresh only that published term. This runs serially with a two-second delay, stops on the first failed request, and cannot use `--incremental`.
- HTTP 429 means rate limiting: stop, wait, then resume with one worker. The CLI default is 32 workers; it can trigger limits.
- Check the final failure count and `exported/<AndrewID>/scrape-manifest.json`. A nonzero exit means the scrape is incomplete. Database verification does not establish scrape completeness.

Course info and prerequisites require separate requests: `/catalog/getcourseinfo/` supplies course metadata, while `/planner/course_prereqs/?course_code=...` supplies the current prerequisite engine's rules. The scraper requests prerequisites without student or plan parameters, preserves academic AND/OR rules and grades, and excludes per-student evaluation results. A failed or malformed prerequisite response fails that course task rather than marking an empty prerequisite set as successfully collected.

To backfill prerequisites in existing exports, rerun the courses command above with `--incremental`. Completed prerequisite fetches, including courses with no prerequisites, are skipped on later incremental runs. Co-requisites remain separate from prerequisites; courses unlocked by a prerequisite are derived from reverse edges, not scraped.

`RUSTC_WRAPPER=` bypasses the optional compiler cache if its server is unavailable.

## Other modes

Use the same command with a different `--mode`:

| Mode | Additional requirements | Output under `exported/` |
| -- | -- | -- |
| `programs` | Stellic cookie | `<AndrewID>/programs/` |
| `syllabi` | Stellic cookie, `CANVAS_TOKEN` | `syllabi/` (URL records only) |
| `ldap` | Existing course exports, `CMU_LDAP_PASSWORD`; no Stellic login | `ldap.json` |
| `all` | Course, program and syllabus requirements; LDAP is optional | All of the above |

### Refresh degree requirements

Use a fresh export directory to collect the entire campus program catalog and every published Stellic audit, including entry-year variants. This requires a Stellic session only. Store the header in the ignored private file described above.

```sh
RUSTC_WRAPPER= cargo run --release -p courses-scraper -- \
  --mode programs --concurrency 4 --cookie-file data/private/stellic-cookie.txt
```

Review `exported/<AndrewID>/programs-manifest.json` for each program's `audit_ids`, the count without published versions and the failure total. Retry an interrupted run with `--incremental` to reuse validated versions. Omit that flag for a fresh release so edits to a previously published version are collected. Use `--program-pattern` only for focused work such as GenEd extraction.

The indexer checks the full inventory, strips student-specific progress from the requirement tree and includes definitions only in the full member database. Keep raw exports private. The degree planner reads these definitions by program and audit ID. A program without a published version has no requirements to import.

Scraping writes local exports. [Indexing and publishing](../courses-index/distribution.md) builds and uploads the public/member databases. The Forgejo **Scrape and Publish Catalog** workflow publishes databases for `courses` and `all`; a course release also runs unfiltered program discovery before building. A programs-only run creates local exports. Build with the complete course exports before publishing.

## Syllabus links

```sh
RUSTC_WRAPPER= cargo run --release -p courses-scraper -- \
  --mode syllabi --concurrency 4 --cookie-file data/private/stellic-cookie.txt
```

Set `CANVAS_TOKEN` before running. This reads the Canvas Syllabus Registry and file metadata. It saves CMU download/page URLs with course, term and section under `exported/syllabi/`; it never downloads documents or uploads them to S3. `--incremental` skips existing URL records. Full runs refresh the links. Canvas may require the downloader to sign in. Unavailable registry entries (404) and individual files (403/404) are skipped with warnings and counted separately. Authentication, rate-limit and other request failures remain errors. Descriptive titles keep their course mapping when recognizable; uncertain course/section mappings remain null, with the original title retained.

Run the indexer against the same `exported/` root to include these records. For CI, `all` collects courses and links before publishing; `syllabi` alone produces a downloadable link-export artifact.

## Clear saved exports

```sh
RUSTC_WRAPPER= cargo run --release -p courses-scraper -- --mode syllabi --clear-cache
```

This deletes that mode's saved scrape exports and exits without login. Use `--mode courses`, `programs`, or `ldap` for those exports; `--mode all` clears all scraper outputs. `--export-root PATH` selects the root. Unrelated files and built databases are preserved. Rebuild before clearing if you still need the saved inputs.
