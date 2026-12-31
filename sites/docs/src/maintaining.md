# Maintainer guide

Start with [development](development.md) for setup, [architecture](architecture.md) for the data flow, and [feature status](features.md) before making product claims.

## Code map

| Location | Responsibility |
| -- | -- |
| `crates/courses-web-api/src/main.rs` | Configuration, OIDC/session middleware, routes, static assets |
| `crates/courses-web-api/src/auth.rs` | Session identity, member access, administrative groups |
| `crates/courses-web-api/src/backend/mod.rs` | Personal schema, SQLite access, errors, Origin guard |
| `backend/catalog.rs`, `backend/search.rs` | Catalog downloads/JSON reads and shared search execution |
| `backend/personal.rs` | Schedules, revisions, shares, saved courses, history |
| `backend/friends.rs`, `backend/finals.rs` | Consent/invites and private calendar imports |
| `crates/courses-web-api/src/catalog_release.rs` | Download, verify, activate, and refresh encrypted catalogs |
| `sites/web/src/lib/catalog-reader.ts` | Typed catalog abstraction |
| `catalog-search.ts`, `search.ts`, `sql/course-search.sql` | Search result types, URL/filter state, shared query |
| `catalog-sqlite.ts`, `catalog-worker.ts` | Authorized snapshot loading and worker lifecycle |
| `session.ts`, `saved-courses.ts` | Session state and local/account stars |
| `components/CourseSearch.svelte`, `CourseListing.svelte`, `CourseCard.svelte` | Search controls, results, and course detail presentation |
| `crates/courses-index/src/catalog/` | Normalization, PageRank, department labels, search projections, syllabus links |
| `crates/courses-index/catalog/` | SQL schema, search/FCE projections, canonical department mapping |
| `scripts/verify_catalog.py`, `scripts/publish_catalog.py` | Artifact verification and encrypted publication |
| `crates/courses-scraper/src/` | Collection from upstream sources |

Paths without a full prefix in the table continue the prefix from the preceding related row.

## Changes to catalog reads

Use parameterized SQL and stable course codes; dense internal IDs from the older in-memory loader are not durable application references. Update the shared query and both Rust/browser fixtures for search changes. Keep full-history JSON behavior separate from browser snapshot coverage.

The indexer owns PageRank, department mapping, full-text indexing, and FCE aggregate precomputation. Do not add survey aggregation to request handlers or the browser. Update the verifier whenever the artifact schema, projections, or protected fields change.

Public/member separation gates downloaded bytes. New restricted fields must be excluded from public payloads and database tables, not only hidden by components. Account changes must dispose the member worker. Member bytes already downloaded cannot be remotely retracted.

## Changes to personal data

Derive the owner from the authenticated principal. Enforce ownership in SQL predicates, exact `Origin` checks on mutations, revision conflicts, and consent checks in the server. Friend acceptance alone must not reveal course history; schedule access requires an explicit friends-only primary selection respecting directional exclusions, or a separate token link.

Preserve existing personal records. Schema version 6 upgrades existing four-year plans to named, owner-scoped plans in a transaction. Each existing plan keeps its revision and is named "My plan". Test upgrades and restarts when changing the personal schema. Never run a catalog importer against the personal database. Back up through SQLite's backup API; see [deployment](deployment.md).

## Documentation and verification

Run the [development checks](development.md#checks) appropriate to the change and build documentation with strict warnings. Keep command examples aligned with the actual CLI and Deno tasks. Describe source completeness from the current `report.json` and `inventory.json`, not old local dataset counts.

Backend tests cover ownership, persistence, consent, revocation, and imports. Search tests exercise a shared fixture across SQL consumers. Real identity-provider sign-in and remote rollout health remain operator checks.
