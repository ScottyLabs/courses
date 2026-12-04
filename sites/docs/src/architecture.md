# Architecture

CMU Courses separates data collection, catalog publication, and personal application data.

## Catalog pipeline

1. `courses-scraper` writes Stellic course/section/program exports and Canvas syllabus URL records under `exported/`.
1. `courses-index --import-catalog exported` normalizes exports, calculates prerequisite PageRank, adds department names and search projections, and creates independently sanitized public/member SQLite catalogs and smaller browser snapshots.
1. `--publish` invokes verification and uploads an encrypted release to object storage. Only a complete upload advances `sqlite-releases/latest.json`.
1. `courses-web-api` downloads and verifies the latest release on startup and every five minutes. Each request uses one catalog generation. Background refresh failures retain the active generation.

The importer and publisher are separate from the scraper. A successful build validates the generated catalog, not scrape completeness or upstream freshness. See [catalog contents](api/data.md) and [publication](courses-index/distribution.md).

## Application reads

The SvelteKit frontend is built as static assets. `courses-web-api` serves those assets, `/auth`, JSON endpoints, and browser database downloads from the same origin at `cmu.courses`.

The active search screen uses a typed catalog reader backed by SQLite WASM in a dedicated worker. It downloads a public snapshot without cookies and requests the member snapshot only after confirmed member access. Search waits for its snapshot; the current frontend does not automatically switch to JSON when a local query fails. The JSON search endpoint remains available and executes the same SQL as the browser.

Browser snapshots contain default course rows and the three newest terms, without program bodies. Full history remains queryable through the JSON API. There is no OPFS cache in the active search reader: snapshots live in worker memory for the page lifetime. Reload to receive a newly published catalog.

## Personal data and identity

Schedules, saved courses, history, friends, and imported finals use a separate persistent SQLite database. Writes always go through authenticated API handlers. Catalog rebuilding and publication never touch that database.

A validated session from the configured CMU OIDC provider establishes membership. The provider controls admission, without an additional application email-verification check. Public exports physically omit restricted fields. Browser visibility is not an authorization boundary. Sessions currently use an in-memory store, so restarts require sign-in again. The personal database is intended for one service instance.

## Services

| Target | Role | Configured production domain |
| -- | -- | -- |
| `web-api` | Svelte frontend, browser API, authentication, SQLite catalogs | `cmu.courses` |
| `docs` | This documentation | `docs.cmu.courses` |
| `api` | Legacy standalone binary catalog service | `api.cmu.courses` |

The legacy service reads its own S3 object and does not consume the new SQLite release manifest. Do not use it as the frontend backend. App deployments and catalog publication are independent; see [deployment](deployment.md).
