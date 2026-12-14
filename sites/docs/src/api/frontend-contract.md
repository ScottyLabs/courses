# Frontend API contract

The active frontend uses browser SQLite for catalog reads and same-origin HTTP for session status, saved courses, semester history, friends, invitations, and course-sharing preferences. Schedule building uses revisioned autosave and private HTTP endpoints, including explicit primary schedule sharing with friends and per-friend exclusions. Finals remain a server-side workflow with no connected frontend interface yet. See [frontend](../frontend.md) and [feature status](../features.md).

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

## Profile request contract

The handwritten `sites/web/src/lib/profile.ts` adapter describes the connected personal workflows. `GET /api/profile/courses?status=...` returns an array of catalog course payloads with `term_id` (empty for saves); an unavailable offering remains as a placeholder. The write body is `{status, term_id}`; deletion uses the same fields in the query. Do not collapse records by course code alone.

The friend picker calls `GET /api/profile/friends/search?q=...`, returning up to eight `{andrew_id, name, status}` matches for a signed-in user. A null status permits a new request; relationship statuses identify existing friends and pending requests. Requests always submit the selected exact Andrew ID.

Friend list items are `{id, name, status, shared_courses, schedule_hidden}` where status is `incoming`, `outgoing`, or `accepted`; the ID identifies the relationship, not a user identity. Shared history codes require mutual consent. `schedule_hidden` is the caller's directional exclusion for that friendship; primary schedule sharing uses separate endpoints documented in the personal API. `GET` and `PUT /api/profile/friend-visibility` use `{share_courses: boolean}`. The website uses `GET /api/profile/friend-link` to obtain a permanent `{url}` with an `add` query. Opening it only prefills a recipient; an explicit normal friend request and recipient acceptance are still required. Legacy token invites return `{id, url}` and require explicit POST redemption; opening a link never mutates friendship. All personal fetches use same-origin credentials and `cache: no-store`. See the full [personal endpoint contract](user.md).

Generated OpenAPI types do not yet cover all these personal endpoints. Treat the backend handlers and documented contract as authoritative until coverage is completed.
