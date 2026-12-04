# Frontend

The SvelteKit application lives in `sites/web`. It uses Tailwind CSS and the shared header, footer, and theme controls in `src/lib/components/`.

## Current screens

| Route | Behavior |
| -- | -- |
| `/`, `/courses` | Ranked course search, filters, sorting, pagination, and expandable course cards |
| `/profile/saved` | Searchable saved-course list using the same catalog/search components |
| `/instructors` | Member-only name/department search and paginated results |
| `/schedules` | Placeholder screen; schedule editing is not connected to the current UI |
| `/profile` | Profile layout; history, friends, and finals destinations are not implemented route pages |

Schedule, history, friend, and finals endpoints exist on the backend. Their presence does not mean the current frontend exposes those workflows. See [feature status](features.md).

## Search and data access

`CourseSearch.svelte` owns the search UI, while `search.ts` parses URL state, normalizes filters, and creates bound search parameters. `catalog-reader.ts` exposes typed reads; `catalog-search.ts` handles ranked search and filter metadata. `catalog-sqlite.ts` connects that reader to `catalog-worker.ts`, which opens SQLite WASM in memory and executes queries away from the main thread.

The shared query in `src/lib/sql/course-search.sql` also powers Rust JSON search. Filter and sort the complete match set before pagination. Keep query values bound, and update shared fixtures when changing behavior. See [course search](api/search.md).

Search has explicit loading, retry, and empty states. It does not fabricate preview courses or automatically fall back to HTTP. The card semester picker supports multiple offerings, newest first, with the latest selected by default. Expanding sections reads covered terms from SQLite and fetches historical terms absent from the small browser snapshot through the JSON API. Section selection does not change the sidebar FCE aggregation window. Description expansion and prerequisite/corequisite popovers are independent controls; course codes are displayed directly in the card, with grouped AND/OR details in the popover. A muted question mark indicates unknown fulfillment, but no personal fulfillment evaluation or history fetch runs. Minimum grades remain in tooltips and full source text.

## Sessions and saved courses

The root layout checks `GET /auth/status`, refreshes it on focus/visibility changes, then preloads exactly one catalog: member for an authorized member, public otherwise. The UI renders immediately while the results area shows loading. Downloads use an application-managed OPFS cache of compressed files keyed by the server's gzip SHA-256. Every load first checks fresh metadata; members use an explicitly authorized version endpoint before any local file is read. A cache hit validates the checksum, decompresses locally, and opens the SQLite worker without a binary request. New gzip-file endpoints preserve compressed bytes rather than applying HTTP Content-Encoding. Storage failure or corruption falls back to a download. Interrupted transfers retry once. A release switch during a download refetches metadata once. Writes run in a dedicated OPFS worker, including on Safari versions before 26; obsolete files are pruned within their audience after a successful save. Signed-out status returns `name: null`; confirmed member access permits the member download. Session changes cancel member downloads, terminate the old member worker, and clear member search results. Sign-out or confirmed loss of access also attempts to clear persistent member files; ordinary reloads retain them. OPFS data is best effort and can be evicted; it never permits offline member access. Sign-in and sign-out navigate to `/auth/login` and `/auth/logout`.

`saved-courses.ts` uses `cmucourses-saved` in localStorage for anonymous stars and `/api/profile/courses` for member stars. The two lists are separate; there is no automatic local-to-account merge.

The server enforces access to member bytes and personal mutations. A browser that previously downloaded member data can retain it. See [access policy](api/usage.md) and [development](development.md).
