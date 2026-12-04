# API usage and access

The web app's API is same-origin at `https://cmu.courses/api`. In local development, Vite proxies it to port 3002. `api.cmu.courses` is a separate legacy binary-catalog service, not a `/v2` JSON API for the current app.

## Catalog endpoints

| Endpoint | Response and access |
| -- | -- |
| `GET /api/health` | Readiness check; catalogs and browser artifacts must be available |
| `GET /auth/status` | Session name and member-access flag; signed-out name is null |
| `GET /api/me` | Member identity and capability flags; requires member access |
| `GET /api/terms` | Public term list |
| `GET /api/courses` | Ranked, filtered, paginated courses; public or member fields according to session |
| `GET /api/courses/{code}?term=S27` | One course; omit term for its default row |
| `GET /api/geneds` | Public source gen ed categories |
| `GET /api/instructors?search=...` | Member instructor list |
| `GET /api/instructors/{id}` | Member instructor detail |
| `GET /api/programs?search=...` | Available program summaries; public catalog is currently empty |
| `GET /api/programs/{id}` | Program tree when available to the caller |
| `GET /api/catalog/version` | Plain/gzip SHA-256 hashes and sizes, format, schema version, audience |
| `GET /api/catalog/member-version` | Same metadata with required member authorization |
| `GET /api/catalog/binary` | Gzipped public browser SQLite, independent of sign-in |
| `GET /api/catalog/member-binary` | Explicit member-only browser snapshot |
| `GET /api/catalog/binary.gz?hash=...` | Public gzip file for explicit browser storage; requires current gzip hash |
| `GET /api/catalog/member-binary.gz?hash=...` | Authorized member gzip file; requires current gzip hash |

```sh
curl 'https://cmu.courses/api/courses?search=systems&sort=relevance&page=1&page_size=20'
```

See [course search](search.md) for filters and result metadata, [downloads](sqlite-backend.md) for snapshot limits, and [personal API](user.md) for authenticated mutations. Catalog JSON search covers full history; the browser snapshots cover only their declared terms.

## Access policy

Public data includes course codes, descriptions, units, prerequisites, offerings, gen eds, and weekly meeting times. Instructor identities, locations, FCEs, syllabus links, and Stellic program trees are excluded from public exports. Member access requires a validated session from the configured CMU OIDC provider. The provider controls admission; the app does not separately filter email domains or require `email_verified`. Project groups determine administrative capability, not catalog membership.

Restricted fields are omitted from the public database itself. FCE filters and sorts require member access. Personal endpoints enforce ownership and consent; a schedule share does not disclose owner identity or restricted catalog fields. API keys are not an implemented alternative to browser OIDC.

`/api/openapi.json` and `/api/scalar` expose the currently annotated routes. Several catalog and personal routes are registered manually and are not included in that generated document.
