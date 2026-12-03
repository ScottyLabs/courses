# Indexing and publishing

Run from the repository root inside `collar dev shell`. The input is the scraper's `exported/` directory.

## Build locally

```sh
RUSTC_WRAPPER= cargo run --release -p courses-index -- --import-catalog exported
python3 scripts/verify_catalog.py
```

Default output: `data/catalog/`. Use `--output PATH` to change it and pass the same path to the verifier with `--root PATH`.

Each build recomputes course PageRank using the shared prerequisite-graph algorithm also used by the in-memory loader. A reference from course C to prerequisite A creates an edge `C -> A`; AND/OR alternatives each contribute one distinct edge. Current exports provide explicit `prereqs.course_codes` extracted from course conditions in the separate prerequisite-rule response; these take precedence over display text, including an explicitly empty list. Older exports fall back to `prereqs.text` or `prereqs.raw_pre_req`, extracting codes in `NN-NNN` form. Duplicate references, self-links and references to courses absent from the catalog are ignored. Co-requisites, anti-requisites and equivalences do not contribute edges.

The shared calculation uses `f64` internally and stores the resulting `f32` scores as SQLite REAL values. PageRank uses damping 0.85, uniform initialization and redistribution from courses with no known prerequisites, stopping at an L1 score change below `1e-7` or after 50 iterations. All courses, including disconnected courses, receive positive scores. `report.json` records node/edge counts, iterations and final delta under `pagerank`; reaching the iteration cap does not imply convergence. The score is stored as `catalog_courses.pagerank` and in each course JSON payload. It is computed once over unique courses, independent of audience and term coverage. The verifier checks normalization and equality across term rows, audiences, payloads and browser snapshots. If no known prerequisite edges are found in a multi-course catalog, the build logs a warning and records it in the report; scores are uniform until prerequisite data is available. Older builds without PageRank metadata remain verifiable.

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

FCE CSVs and LDAP output are not yet imported.
