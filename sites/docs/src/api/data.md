# Catalog data

The SQLite pipeline reads Stellic exports under `exported/<AndrewID>/courses_history/` and `programs/`, plus Canvas URL records under `exported/syllabi/` and an encrypted FCE source CSV from the CDN. See [scraping](../courses-scraper/running.md) and [indexing/publishing](../courses-index/distribution.md).

## Artifacts

| Artifact | Contents |
| -- | -- |
| `public.sqlite` | Full course history, descriptions, prerequisites, units, gen eds, weekly meeting times, PageRank, department lookup, text index |
| `member.sqlite` | Full history plus instructor identities, locations, available Stellic program trees and syllabus URLs; FCE tables when populated |
| `public-browser.sqlite`, `member-browser.sqlite` | Default course rows and three newest terms; no program bodies or raw FCE observations |
| `*-browser.sqlite.gz` | Compressed browser snapshots |
| `report.json` | Current build counts, term/date coverage, PageRank statistics, warnings |
| `inventory.json` | Input paths, sizes, modification times, and SHA-256 hashes |

Every database includes `catalog_departments(code, name)`. See [department names](departments.md). [Search projections](search-index.md) define FTS and FCE tables and their indexes. Public databases contain no FCE observations or aggregates.

The importer uses a public-field allowlist and produces independently sanitized artifacts. Instructor identities, locations, FCEs, syllabi, and Stellic program trees are excluded from public data. Personal schedules and profiles live in a separate server database and are never published.

## Provenance and completeness

Read the generated report and inventory for the actual release rather than relying on old dataset counts. Missing upstream descriptions, dates, instructors, and rooms remain missing. File modification times are not verified scrape dates. A successful catalog verification does not establish scrape completeness.

Every course receives prerequisite PageRank in both `catalog_courses.pagerank` and its JSON payload, identical across audiences, term rows, and browser snapshots. The score measures prerequisite centrality, not enrollment. Search blends it with text relevance. `prerequisite_codes` and `prerequisite_tree` retain available prerequisite rules; corequisites stay separate. Unlocks are a reverse prerequisite relationship, not another scraped field.

Syllabus records retain course, term, and section and link to CMU Canvas. Documents are neither embedded in SQLite nor hosted by this publisher. Missing program exports produce an empty program catalog. FCE observations populate member-only tables and response-weighted summaries, with missing metrics kept null and Teaching Assistant rows excluded from averages. The SQLite importer does not ingest LDAP output, CourseWeave snapshots, old legacy catalogs, or downloaded syllabus documents.

## Publication and access

Publishing verifies integrity, public-data exclusions, browser coverage, search projections, and gzip contents before uploading. Six database artifacts and the independently maintained FCE source CSV are encrypted before reaching S3; raw exports and personal data are not uploaded. Only a complete upload advances `sqlite-releases/latest.json`.

The backend verifies/decrypts the latest release at startup and checks every five minutes. Failed background refreshes retain the active generation. The key stays server-side; browsers receive public SQLite anonymously or member SQLite after verified CMU access. Authorized members can retain downloaded bytes.

See [SQLite downloads](sqlite-backend.md), [API access](usage.md), and [deployment](../deployment.md).
