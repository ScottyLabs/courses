# Indexing and publishing

Run from the repository root inside `collar dev shell`. The input is the scraper's `exported/` directory.

## Build locally

```sh
RUSTC_WRAPPER= cargo run --release -p courses-index -- --import-catalog exported
python3 scripts/verify_catalog.py
```

The CLI fetches the encrypted FCE source from the CDN and verifies/decrypts it with `CATALOG_ENCRYPTION_KEY`. Plaintext is kept in a private temporary file and removed when the build finishes. `--fce-csv PATH` selects an explicit local CSV instead; `FCE_MANIFEST_URL` overrides the HTTPS source manifest. A missing or invalid source fails the build. The tracked CSV is not an automatic fallback.

Default output: `data/catalog/`. Use `--output PATH` to change it and pass the same path to the verifier with `--root PATH`.

Each build recomputes course PageRank using the shared prerequisite-graph algorithm also used by the in-memory loader. A reference from course C to prerequisite A creates an edge `C -> A`; AND/OR alternatives each contribute one distinct edge. Current exports provide explicit `prereqs.course_codes` extracted from course conditions in the separate prerequisite-rule response; these take precedence over display text, including an explicitly empty list. Older exports fall back to `prereqs.text` or `prereqs.raw_pre_req`, extracting codes in `NN-NNN` form. Duplicate references, self-links and references to courses absent from the catalog are ignored. Co-requisites, anti-requisites and equivalences do not contribute edges.

The shared calculation uses `f64` internally and stores the resulting `f32` scores as SQLite REAL values. PageRank uses damping 0.85, uniform initialization and redistribution from courses with no known prerequisites, stopping at an L1 score change below `1e-7` or after 50 iterations. All courses, including disconnected courses, receive positive scores. `report.json` records node/edge counts, iterations and final delta under `pagerank`; reaching the iteration cap does not imply convergence. The score is stored as `catalog_courses.pagerank` and in each course JSON payload. It is computed once over unique courses, independent of audience and term coverage. The verifier checks normalization and equality across term rows, audiences, payloads and browser snapshots. If no known prerequisite edges are found in a multi-course catalog, the build logs a warning and records it in the report; scores are uniform until prerequisite data is available. Older builds without PageRank metadata remain verifiable.

## GenEd mappings

GenEd membership comes from `crates/courses-index/catalog/geneds.json`, independently of Stellic's `offering_tags`. Tags such as `specific_sem` and `intermittent` describe scheduling and are never GenEd requirements. Each mapping has a stable ID, college, category, approved course codes, source URL, retrieval date, and source hash. The indexer attaches IDs to course `gened_tags` and writes matching categories to `catalog_geneds` in both audiences and browser projections. Only courses present in the catalog appear in category membership.

The bundled snapshot covers published GenEd collections across SCS, Dietrich, MCS, CIT, Tepper, CFA, BXA, Science and Humanities Scholars, and Qatar, including degree and entry-year variants. These are candidate-course filters, not degree-completion decisions. Major-dependent branches, grades, section restrictions, and double-counting limits still require consulting the degree audit. Program audit trees remain member-only. The browser separates college, program, and entry year/catalog, then offers searchable requirements grouped by their original hierarchy. It remembers these browsing preferences locally; the selected GenEd ID restores its scope from the URL.

The shared display catalog at `sites/web/src/lib/data/gened-navigation.json` maps known curriculum titles to explicit program and cohort metadata. The indexer writes versioned `navigation` fields into each public category, retaining the original name, ID, hierarchy, and course memberships. Entry-year ranges and catalog years remain distinct. Explicit SCS program conditions on subrequirements are preserved; unknown curricula retain their original titles rather than receiving guessed degree assignments. Short labels and active-filter chips omit repeated context, while official titles remain available in the UI. Older database releases use the same display catalog as a compatibility fallback. Categories are visually deduplicated only when the indexer's equivalence key confirms identical original requirements, source scope, normalized hierarchy, and full approved-course sets, including courses absent from the current catalog.

Refresh the [published program collections](../courses-scraper/running.md#other-modes), then run:

```sh
python3 scripts/import_geneds.py --source stellic --as-of S27
```

Select the intended eligibility semester explicitly. The importer expands course lists, department prefixes, code patterns/ranges, and the school selectors present in the source. It applies exclusions, per-course unit minima, and inclusive start/end terms. Unsupported selectors or rule types fail instead of producing guessed eligibility. Checks that only measure GPA or progress, and collections marked DELETE, do not become course categories. Shared course lists are deduplicated in the checked-in source and expanded into each database category by the indexer.

Review the mapping diff, then rebuild, verify, and publish. The optional `--source scs` adapter imports the explicit official SCS lists; `--html PATH` accepts a downloaded official page for that adapter. It fails on missing, duplicate, or empty expected categories. Use a separate `--output PATH` for this narrower source so it does not replace the complete snapshot. Pushing code alone does not update catalog data.

## Build and publish

```sh
collar dev run -- secretspec --reason 'Publish CMU Courses catalog' run \
  -p openbao -P prod -S catalog_publish -- \
  env RUSTC_WRAPPER= cargo run --release -p courses-index -- \
  --import-catalog exported --publish
```

`--publish` builds the databases, then calls the publisher. The publisher **always verifies before any S3 upload**, including when called directly. Failed integrity, public-field exclusion, coverage or gzip checks abort publication. This checks the generated data; review the scraper's failure count separately.

The publishing scope supplies `CATALOG_ENCRYPTION_KEY` and `CDN_*` credentials. The project shell includes Python, boto3 and cryptography. Outside it, install `scripts/publish-requirements.txt`; `CATALOG_PUBLISH_PYTHON` selects another interpreter.

To upload an existing build without rebuilding, use `python3 scripts/publish_catalog.py --root data/catalog` in the same scoped environment. It runs the same verification.

## Files and updates

- `public.sqlite`, `member.sqlite`: full history for the backend.
- `public-browser.sqlite`, `member-browser.sqlite`, and their `.gz` files: default rows and the three newest terms for browsers.
- `report.json`, `inventory.json`: local counts, warnings and source inventory; not uploaded.

Publishing encrypts the six database artifacts under `s3://cdn-courses/sqlite-releases/<release-id>/`. Only after all uploads succeed does it update `sqlite-releases/latest.json`. `deployments/catalog.json` is a local release record; committing it is unnecessary for activation.

Development and production check the remote manifest on startup and every five minutes. They verify/decrypt new releases and switch atomically; failed refreshes keep the working data. Existing browser tabs pick up new data on reload. Member downloads require verified CMU sign-in. Personal user databases are never uploaded.

The importer reads Stellic course/section/program exports and Canvas URL records from `exported/syllabi/`. Member course records retain all syllabus URLs; term records select that term's links, and section records select matching section links. Original summer-II registry labels are preserved while matching the catalog's summer term. Links without matching section metadata stay available at course/term level. The member-only `catalog_syllabi` table retains all links, including those without matching course metadata.

Only URLs are stored; downloads come from CMU Canvas. The public database excludes them. Older `.url` page exports also work; old local PDF/DOC files are ignored. Run [syllabus scraping](../courses-scraper/running.md#syllabus-links) before indexing to populate links. Missing exports produce zero syllabus links in `report.json`.

Full member catalogs retain FCE observations in `catalog_fces` and response-weighted course summaries. Browser snapshots omit raw observations and intermediate `catalog_fce_summary` rows, retaining the materialized rating/workload windows and embedded course summaries. The indexer builds the rating/workload search windows before generating browser snapshots. Public artifacts contain no FCE observations, summaries, or numeric aggregates. LDAP output is not imported.

### Instructor FCE history

`catalog_instructor_fces` exposes all available instructor/course/semester summaries in both member databases, independently of the browser's three-term course offering window. The underlying `catalog_instructor_fce_data` table uses typed columns and a primary key beginning with instructor ID; the JSON view keeps reader queries stable without duplicating JSON keys across every stored metric. Each row retains all FCE metrics, a response weight for each metric, observation and respondent counts, and enrollment totals. Missing scores stay null; zero-response surveys do not affect scores. Response rates use total responses divided by total enrollment when both counts are complete. The browser combines these sufficient statistics for the selected semesters, seasons, and courses, using each metric's own response count.

The indexer links exact normalized instructor names first. Middle-name and initial variants require unique course-supported matches; different full first names are never merged just because they share an initial. Ambiguous or unmatched survey names receive stable `fce:` IDs, preserving historical instructors and courses absent from the current course catalog. Placeholder names are excluded. Instructors without section or survey activity remain addressable by ID but are omitted from directory results; recent activity sorts before names.

The full member database retains every source observation, including unattributed records. TA records, missing names, and invalid course numbers are reported separately rather than silently attached to a faculty member. `report.json` records identity-link counts and summary coverage under `instructor_fces`, with `instructor_fce_version: 1`. The verifier independently checks summary weights against the raw observations and confirms identical full/browser member history and no public disclosure. Existing releases remain readable, but must be rebuilt and published to gain instructor FCE history.

Full course pages read original section-level observations through the authenticated `GET /api/courses/{code}/fces` endpoint. This uses the full member database's existing course/term index, preserving every available semester, instructor, section, respondent count, enrollment count, and FCE metric without enlarging browser snapshots. The page defaults to all semesters, supports instructor and season filters, and exposes every metric in both per-instructor summaries and the original record table. TA records are opt-in and labeled separately. Counts represent instructor evaluations and may include the same students evaluating different instructors. These responses use the API's private, no-store cache policy.

## Encrypted FCE source

The FCE source is maintained separately from catalog releases. There is currently no FCE scraper: an operator supplies a CSV and uploads it encrypted with the catalog key. Publishing the databases does not refresh this source.

```sh
secretspec --reason 'Publish encrypted FCE source' run \
  -p openbao -P prod -S catalog_publish -- \
  python3 scripts/fce_source.py publish --csv /path/to/fces.csv
```

The publisher validates the CSV, gzip-compresses it, and encrypts it with AES-256-GCM, a fresh nonce, and the FCE format marker as authenticated data. Only ciphertext is uploaded to `sources/fce/<id>/fces.csv.enc`. `sources/fce/latest.json` advances only after the upload succeeds. Builds check ciphertext/plaintext hashes, authenticated decryption, headers, size limits, and row count. A wrong key or failed download aborts the build.

`report.json` records `fce_rows` and the source plaintext SHA-256 for provenance. The verifier checks raw FCE row counts in full member databases, absence of raw/intermediate rows from browser projections, equality of precomputed windows with the full catalog, and absence of private metrics from public files. `browser_projection_version: 2` in the report identifies the trimmed projection; older releases remain verifiable. Existing catalogs need rebuilding and publishing to receive these observations; pushing code alone does not update catalog data.
