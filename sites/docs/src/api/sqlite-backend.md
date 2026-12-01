# SQLite backend and browser handoff

Implemented in `courses-web-api`; replaces the web app's DuckDB/custom-binary catalog transport. The separate `courses-api` crate is not the browser backend.

## Run

```sh
# Inside collar dev shell, which loads the OIDC environment and catalog key:
cargo run -p courses-web-api
# In sites/web:
deno task dev
```

Development and deployments follow `https://cdn.scottylabs.org/courses/sqlite-releases/latest.json` by default. Set `CATALOG_MANIFEST_URL` to use another HTTPS release manifest. On first startup the API downloads, decrypts, and verifies all six artifacts, then caches the generation beside the user database under `catalogs/<release-id>/`. Startup checks the remote manifest and reuses cached files for the same release. Running backends check every five minutes, validate a complete new generation, and switch subsequent requests atomically. Failed refreshes retain the working generation; startup requires access to the remote manifest. Browser tabs receive the updated snapshot on reload. `CATALOG_ENCRYPTION_KEY` is required for an uncached release. S3 access credentials and a local scrape are not required to develop against an existing release.

To work with your own scrape, run `cargo run --locked --release -p courses-index -- --import-catalog exported`, then `python3 scripts/verify_catalog.py`, and explicitly start the API with `CATALOG_DIR=data/catalog`. Leave `CATALOG_DIR` unset to use remote releases; older development shells may need `unset CATALOG_DIR` before re-entering the shell. Publishing with `scripts/publish_catalog.py` uploads the encrypted artifacts, then advances `sqlite-releases/latest.json` only after all six uploads succeed. It also writes `deployments/catalog.json` as a release record; a commit or application deployment is not needed to activate catalog updates.

`APP_URL` must exactly match the browser origin (including port), e.g. `http://localhost:5173`. HTTPS enables Secure session cookies. OIDC still uses the configured Keycloak issuer/client and Ricochet relay. The issuer must supply `email` and `email_verified: true`; only `cmu.edu` and its subdomains are accepted. Project membership alone no longer grants access. Verify that the issuer's university identity mapping actually verifies email ownership before deployment. No development login bypass exists. Live CMU login was not exercised in this change.

`USER_DB_PATH` (or Kennel's provisioned `DATABASE_PATH`) is a durable SQLite database using WAL and a busy timeout. Mount it on persistent storage, keep it outside `STATIC_DIR`, and back it up with SQLite's backup API (do not copy only the main file during writes). This is a single-host deployment; replicas require a shared transactional storage design. Sessions currently use the existing in-memory store: restart requires sign-in, but schedules and saved courses remain. Catalog files are read-only and separate from personal data. Generated exports and databases are gitignored.

## Access and endpoints

Anonymous users can read courses, descriptions, prerequisites, units, terms, gen eds, and weekly times. Stellic program audits are available to CMU members. The public DB never contains structured instructor identity, FCE data, or meeting locations. CMU users receive a separate member database. JSON uses the same audience split. `min_fce` queries and instructor routes require CMU identity. Missing login returns 401; an authenticated non-CMU identity returns 403.

Implemented routes:

- `GET /api/terms`, `/api/courses`, `/api/courses/{code}`
- `GET /api/instructors`, `/api/instructors/{id}`, `/api/geneds`
- `GET /api/catalog/version`, `/api/catalog/binary`
- `GET /api/programs?search=...`, `/api/programs/{id}`
- `GET, POST /api/schedules`; `PUT, DELETE /api/schedules/{id}`
- `POST, DELETE /api/schedules/{id}/share`; `GET /api/shared-schedules/{id}`
- `GET /api/profile/courses?status=saved`
- `PUT, DELETE /api/profile/courses/{code}` (saved/taking/taken)

Schedule updates require the returned integer `revision`; concurrent stale updates return 409. Ownership is checked on every mutation. Course and section IDs must belong to the selected term. Shares are random, read-only, revocable, and omit owner identity. `program_id` can be stored with a schedule. All cookie mutations require an exact `Origin: APP_URL`; requests are limited to 128 KiB. Responses use `private, no-store` and `Vary: Cookie`.

Saved courses now load from and save to the API after login. Anonymous stars remain local drafts, without copying protected fields. Personal mutations never run against the browser database. `taking` and `taken` are separate from stars and require `term_id` on mutations; removing a star preserves history.

Friendship requests, expiring invites, explicit sharing consent, persistent course history and personal finals imports are now implemented. See [personal API](user.md) for their contracts. The generated OpenAPI currently describes the auth/health routes; the route list above and `contracts.ts` describe these new handlers.

## Browser catalog

`public.sqlite` and `member.sqlite` contain the full imported history for server queries. Smaller `*-browser.sqlite` files contain default course rows plus the three latest terms; older term queries fall back to the server. Programs remain API-served. Gzipped browser files are about 4.4-7.0 MB over the wire; sizes vary with catalog coverage. SQLite WASM runs in a worker and is bundled by Vite, with no external CDN.

First reads use JSON while WASM and the correct audience's database load. After schema validation, covered queries use local SQL. Initialization/query failure falls back to JSON. The OPFS cache is partitioned by identity/permissions and content hash, and rechecks server access before opening a cached file. Downloaded bytes are SHA-256 checked. Account changes terminate the worker; logout clears the cache. Session checks repeat after 60 seconds of local use. Revocation cannot retract bytes already delivered to an authorized browser.

Publish the generated directory as a unit (stage a generation, then switch `CATALOG_DIR` and restart); do not expose raw exports through static hosting or an unauthenticated object store. The importer retains all source files and records an inventory; only explicitly selected fields reach the public database.

## Requirements refresh

Use `cargo run -p courses-scraper -- --mode programs --concurrency 4` in the authenticated scraping environment to refresh Stellic program audits, then rebuild the catalog from an export root that also contains course data. The SQLite builder places program audits in the member API database.

### Targeted Spring 2027 refresh

Sign in to Stellic in a browser. In DevTools > Network, open `planner/getstudentprofile/` and copy the **Cookie request-header value** into `data/private/stellic-cookie.txt` (including `csrftoken`). Do not put the cookie in a chat, command-line argument, or committed file. The private directory is ignored by Git. No CMU password, Duo code, Canvas token or LDAP password is needed for the course/section-only run.

```sh
cargo run -p courses-scraper -- --mode courses --term S27 --concurrency 1 \
  --cookie-file data/private/stellic-cookie.txt --export-root exported/spring-2027
# Build from the output root containing the per-user directory:
cargo run --locked --release -p courses-index -- --import-catalog exported/spring-2027
python3 scripts/verify_catalog.py
```

Explicit term mode first checks that the public CMU SOC publishes the requested semester, before making authenticated requests. It processes published course codes serially with a two-second delay and stops on the first failed course. This limits traffic but is not a guarantee against account restrictions.

Explicit term mode bypasses the historical relative-year cap and refuses `--incremental`. It requests course info plus Spring 2027 sections and rejects returned dated sections for a different term. It records completion/failure counts in `scrape-manifest.json`; any failed request makes the run unsuccessful. The catalog reflects the Stellic export directory selected at build time. Before publishing, inspect actual section counts/dates: a successful empty response does not establish that Spring 2027 registration data is published. The existing `physical_year=2026` parameter is retained for the current 2026 Stellic planning context; verify it against a real Spring 2027 browser request if the service returns a different term or empty results.

## Completion checks

Validated October 23, 2026: 7 backend/auth tests, 4 scraper tests, 10 frontend tests, 2 CourseWeave conversion tests, Svelte checks (no errors or warnings), and the production frontend build. Full public/member catalog integrity, audience isolation, and S27 counts pass. The real browser smoke test passes API warmup, SQLite WASM worker handoff, public-field exclusion and disposal.

Schedules support reopening, deletion and disabling share links in the UI. Changing semesters clears selected sections and reloads course details; courses not offered in the new semester must be removed before saving. Major requirement references reload with saved schedules.

See the [deployment runbook](../deployment.md) for persistent storage, encrypted catalog releases, the rollout status and live acceptance checks.
