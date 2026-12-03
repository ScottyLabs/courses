# Catalog data

The active SQLite pipeline reads Stellic exports from `exported/<AndrewID>/courses_history/` and `programs/`, plus Canvas link records under `exported/syllabi/`. See [scraping](../courses-scraper/running.md) and [indexing/publishing](../courses-index/distribution.md) for commands.

## Contents

| Artifact | Contents |
| -- | -- |
| `public.sqlite` | Full course history, prerequisites, units, gen eds and weekly meeting times |
| `member.sqlite` | Full history plus instructor identities, meeting locations and available Stellic program trees and syllabus URLs |
| `*-browser.sqlite` | Default course rows and three newest terms; no program bodies |
| `*-browser.sqlite.gz` | Compressed browser downloads |
| `report.json` | Counts, terms, date ranges and warnings |
| `inventory.json` | Source paths, sizes, modification times and SHA-256 hashes |

The importer uses an allowlist. Public data excludes instructor identities, FCEs, syllabi, meeting locations and Stellic program trees. Personal schedules and profiles live in a separate server database.

Syllabus URLs retain their original term and section and link directly to CMU Canvas. Documents are neither embedded in SQLite nor hosted on S3. The current SQLite importer does not consume FCE CSVs, LDAP output, old downloaded syllabus files, CourseWeave snapshots or the older legacy catalogs. A successful build does not imply those datasets are present. Missing program exports produce an empty program catalog. File modification times are not verified scrape dates.

Every course has a numeric `pagerank` in both the `catalog_courses` SQL projection and its JSON payload. The indexer computes this from the deduplicated course prerequisite graph before producing audience or term rows. Scores are identical across public/member catalogs, historical term rows and browser snapshots. They are positive and sum to approximately one over distinct courses (the `term_id=''` rows). This is prerequisite centrality, not measured enrollment or student popularity; search can blend it with text relevance. Existing API and frontend sort behavior is unchanged. The JSON payload also preserves `prerequisite_codes` and `prerequisite_tree` from current exports (null for older exports). Prerequisites, including AND/OR alternatives and minimum grades, stay separate from `corequisites`. Unlocks are the reverse prerequisite relationship and are not scraped or stored as another source field.

## Storage and access

Publishing verifies integrity, public-data exclusions, browser coverage and gzip contents before uploading. Only the six encrypted database artifacts reach S3; raw exports and personal data stay out. The publisher advances `sqlite-releases/latest.json` after all uploads succeed.

The backend downloads, authenticates and decrypts the latest release on startup. It checks for updates every five minutes and retains the working generation if refresh fails. The encryption key stays on the backend. The browser receives public SQLite anonymously and member SQLite after verified CMU sign-in. An authorized member can retain any bytes they download.

For schema and endpoint details, see the [SQLite backend](sqlite-backend.md). For publishing credentials and rollback, see [deployment](../deployment.md).
