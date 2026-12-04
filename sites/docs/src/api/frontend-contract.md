# Frontend API contract

The active frontend uses browser SQLite for catalog reads and same-origin HTTP for session status and saved-course writes. Additional personal workflows are implemented server-side but are not yet connected to route pages. See [frontend](../frontend.md) and [feature status](../features.md).

## Contract sources

| Surface | Source of truth |
| -- | -- |
| Session status and identity | `crates/courses-web-api/src/auth.rs`, `sites/web/src/lib/session.ts` |
| Typed browser catalog reads | `sites/web/src/lib/catalog-reader.ts`, `catalog-search.ts` |
| Search request/result behavior | `sites/web/src/lib/search.ts`, shared SQL, `backend/search.rs` |
| Catalog JSON and downloads | `crates/courses-web-api/src/backend/catalog.rs` |
| Saved stars | `sites/web/src/lib/saved-courses.ts`, `backend/personal.rs` |
| Schedules, history, friends, finals | [Personal API](user.md) and the corresponding backend handlers |

`sites/web/src/lib/api.d.ts` is generated from `/api/openapi.json`. The OpenAPI document currently covers the annotated auth/health routes, not every manually registered backend route. Do not use it as a complete catalog/personal endpoint inventory.

Catalog reads are described in [API usage](usage.md), [search](search.md), and [SQLite downloads](sqlite-backend.md). Personal mutation requests require the session cookie and an exact `Origin` matching `APP_URL`; no browser-managed bearer token is used.
