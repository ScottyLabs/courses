# Feature status

This describes the code on `main`, not a guarantee that a particular deployment or catalog release is healthy. Check [deployment](deployment.md) for rollout validation.

| Feature | Current browser behavior | Backend/data boundary |
| -- | -- | -- |
| Course search | Ranked text/code search, filters, explicit sorts, URL state, totals, pagination | Shared SQL in browser SQLite and JSON API |
| Course details | Descriptions, units, prerequisites/corequisites, terms, expandable cards | Missing upstream fields stay missing |
| Departments | Readable names and stable two-digit filter IDs | Index-owned mapping in all catalog artifacts |
| FCEs and workload | Member-only metrics, window selection, rating filters, sorts | Requires populated precomputed FCE tables; availability depends on the published release |
| Saved courses | Anonymous local stars and authenticated account stars | Separate lists with explicit import; server persistence for members |
| Instructors | Member-only search/list | Names and departments depend on source coverage |
| Schedules and sharing | Create/open/edit/delete schedules, choose courses and sections, weekly calendar with overlaps, autosave, explicit name editing, compact collapsible section choices, revision recovery, read-only share/revoke links, one primary friends-only schedule, per-friend hiding and section annotations | Owner-scoped CRUD, revisions, section validation, share/revoke endpoints exist |
| Taking/taken history | Add/remove and filter current/taken courses by semester, preserving repeats | Owner-scoped per-term history API |
| Friends and invitations | Incoming/outgoing requests, accept/decline/remove, invitation links, sharing settings | Accepted friendship plus mutual opt-in required for same-term course intersection |
| Finals | Interface deferred until S27 finals are available; existing imports may be supported, with no historical backfill planned | Private per-term SIO calendar import, read, delete endpoints exist |
| Four-year degree plans | Create, duplicate, rename and switch between private plans. Compare planned courses against Stellic and custom requirements, with shared profile history. Choose the source plan when adding courses to a weekly schedule. | Each plan has its own revision. List and create at `/api/degree-plans`, update at `/api/degree-plan`, delete at `/api/degree-plans/{id}?revision=N`. Search Stellic program and entry-year versions from the member-only `/api/programs` catalog |

## Data limits

- PageRank measures prerequisite centrality, not enrollment or measured popularity.
- FCE projections are built by the indexer, never aggregated by the frontend or API. The SQLite importer reads an encrypted FCE source CSV, preserves member-only observations, and computes response-weighted windows. A successful course scrape does not refresh this independently maintained survey source.
- A catalog build imports the inputs supported by that builder. Old legacy datasets, CourseWeave snapshots, and LDAP output are not automatically part of the current SQLite pipeline.
- The planner estimates progress using self-reported history, current courses and planned courses. Verify the catalog year, grades, substitutions, double counting and rules marked for review with an advisor or in Stellic. Students can enter additional requirements and their degree unit target.
- There is no authoritative university-wide finals feed. The API uses a user's own calendar import.
- Sessions are in memory. Personal SQLite storage supports one service instance per database.

## Remaining work

Prioritize production rollout checks and real-account testing of profiles, friendships, and schedules. In particular, verify primary schedule replacement, selected-section annotations, directional friend exclusions, and independent token links with two CMU accounts. Fixture/browser checks and middleware tests do not replace those checks. Complete personal endpoint OpenAPI/type coverage as a separate maintenance task.

The December 14, 2026 anonymous production probe passed, including the friend schedule read endpoints. Deployed revision, live private migration, and real-account workflows remain unverified; see the [deployment verification record](deployment.md#verification-on-december-14-2026).

Finals are deferred until S27 exam data is available. The agreed future location is `/schedules/finals`, with Schedule and Finals tabs under Schedules. Do not scrape or backfill past finals; preserve and inspect existing private imports when that work resumes.
