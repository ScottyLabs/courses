# Frontend

The SvelteKit application lives in `sites/web`. It uses Tailwind CSS and the shared header, footer, and theme controls in `src/lib/components/`.

## Current screens

| Route | Behavior |
| -- | -- |
| `/`, `/courses` | Ranked course search, filters, sorting, pagination, and expandable course cards |
| `/profile/saved` | Saved courses with department/level filters, removal, and explicit browser-save import |
| `/instructors` | Member-only name/department search and paginated results |
| `/schedules` | Autosaved weekly schedules, section selection, token links, and a primary friends-only schedule |
| `/profile` | Profile landing page with links to implemented course and friend workflows |
| `/profile/current` | Add/remove currently taking courses by semester; filter by department, level, semester |
| `/profile/completed` | Course history by semester, including repeats; independent saved stars |
| `/profile/friends` | Requests, accept/decline/cancel/remove, invitations, mutual course-sharing settings |

The finals interface remains a follow-up milestone. See [feature status](features.md).

## Search and data access

Course search and the instructor directory share viewport header/footer controls: both are visible at the top, slide out on downward scrolling, and immediately return when scrolling upward. Desktop filter sidebars fit between the visible controls and expand when they hide. Other routes retain normal document layout. Reduced-motion preferences disable the slide animation.

`CourseSearch.svelte` owns the search UI, while `search.ts` parses URL state, normalizes filters, and creates bound search parameters. `catalog-reader.ts` exposes typed reads; `catalog-search.ts` handles ranked search and filter metadata. `catalog-sqlite.ts` connects that reader to `catalog-worker.ts`, which opens SQLite WASM in memory and executes queries away from the main thread.

The shared query in `src/lib/sql/course-search.sql` also powers Rust JSON search. Filter and sort the complete match set before pagination. Keep query values bound, and update shared fixtures when changing behavior. See [course search](api/search.md).

Search has explicit loading, retry, and empty states. It does not fabricate preview courses or automatically fall back to HTTP. The card semester picker supports multiple offerings, newest first, with the latest selected by default. Expanding sections reads covered terms from SQLite and fetches historical terms absent from the small browser snapshot through the JSON API. Section selection does not change the sidebar FCE aggregation window. Description expansion and prerequisite/corequisite popovers are independent controls; course codes are displayed directly in the card, with grouped AND/OR details in the popover. A muted question mark indicates unknown fulfillment, but no personal fulfillment evaluation or history fetch runs. Minimum grades remain in tooltips and full source text.

## Sessions and saved courses

The root layout checks `GET /auth/status`, refreshes it on focus/visibility changes, then preloads exactly one catalog: member for an authorized member, public otherwise. The UI renders immediately while the results area shows loading. Downloads use an application-managed OPFS cache of compressed files keyed by the server's gzip SHA-256. Every load first checks fresh metadata; members use an explicitly authorized version endpoint before any local file is read. A cache hit validates the checksum, decompresses locally, and opens the SQLite worker without a binary request. New gzip-file endpoints preserve compressed bytes rather than applying HTTP Content-Encoding. Storage failure or corruption falls back to a download. Interrupted transfers retry once. A release switch during a download refetches metadata once. Writes run in a dedicated OPFS worker, including on Safari versions before 26; obsolete files are pruned within their audience after a successful save. Signed-out status returns `name: null`; confirmed member access permits the member download. Session changes cancel member downloads, terminate the old member worker, and clear member search results. Sign-out or confirmed loss of access also attempts to clear persistent member files; ordinary reloads retain them. OPFS data is best effort and can be evicted; it never permits offline member access. Sign-in and sign-out navigate to `/auth/login` and `/auth/logout`.

`saved-courses.ts` uses `cmucourses-saved` in localStorage for anonymous stars and `/api/profile/courses` for member stars. The two lists are separate. Signed-in users can explicitly import browser saves from `/profile/saved`. Each successful import is removed from localStorage; a partial failure preserves unimported codes for retry. Nothing is imported automatically or silently assigned to the next account.

`ProfileCourses.svelte` uses the existing personal HTTP API for account saves and history. Anonymous saves resolve course details over public HTTP. All lists expose loading, empty, filtered-empty, retryable load and mutation errors. A missing catalog offering remains visible and removable. `CourseCard.svelte` links to full course pages; history rows retain the selected semester without inventing section selections or meeting times. Repeated courses have separate course/semester keys. The add-course picker searches the local catalog by partial code or title, accepts codes with or without a dash, and tolerates minor spelling mistakes. Selecting a semester restricts suggestions to its offerings. Arrow keys and Enter select a result; Escape dismisses suggestions. History does not record grades or certify prerequisites.

The friends page groups incoming, outgoing, and accepted relationships. Its name/Andrew-ID picker uses authenticated fuzzy search with a short debounce, cancellation of stale requests, and at most eight results. Results show the name and Andrew ID; existing friends and pending requests are labeled and cannot be requested again. Arrow keys and Enter select a person. Permanent add links retain their exact-ID prefill. Share Link displays a permanent `/profile/friends?add=andrewid` shortcut. Opening it prefills the Andrew ID after sign-in; the visitor explicitly sends a normal friend request and the recipient must accept it. These links never expire and do not grant acceptance or course access. Previously issued token invitations remain supported for their original lifetime. Sign-in from a profile notice preserves the local profile destination, including an invitation query. Sharing preferences can be read and updated independently from friendship acceptance. Feedback appears in a dismissible toast above the page; success notifications disappear after four seconds. Link controls stay beside the add-friend form instead of appearing in the friends list. The page displays the mutually opted-in same-term course-history intersection and offers a directional Hide my schedule checkbox on each accepted friend. This checkbox controls the separate friends-only primary schedule, not token links or course-history sharing.

Profile navigation follows the desktop sidebar and mobile section layout with normal links, active-page indication, keyboard focus, and document scrolling. Session checks finish before private views render; unavailable checks offer retry. Expired API sessions trigger a fresh session check and a sign-in notice. Personal responses bypass caches and never enter catalog artifacts.

The server enforces access to member bytes and personal mutations. A browser that previously downloaded member data can retain it. See [access policy](api/usage.md) and [development](development.md).

## Optimize sections

Add courses to a semester schedule and select **Optimize sections** to preview a week without overlaps. The planner chooses one section of each listed type per course, such as a lecture and a recitation. Every meeting needs a known day, start and end. Back-to-back meetings are allowed.

By default, the planner keeps as many current choices as possible. Set preferences for class days, start times and gaps to rank the combinations that fit. A bounded backtracking search tries the section types with the fewest options first. If it reaches its limit, the preview flags the best result found so far. **Apply sections** updates the draft and triggers autosave. **Cancel** restores the original calendar.

## Schedule friends

The schedule header has a Share with friends checkbox. Checking it selects the current schedule as the owner's single primary across all semesters; selecting another replaces it. This preference is stored separately from revisioned schedule content, so routine autosaves cannot undo it. Share still generates/reuses an independent read-only token link. Friend schedule reads require accepted friendship, an explicit owner selection, a matching semester, and no owner exclusion for that friendship. Names appear in matching course search suggestions and course cards, with names beside selected sections. Refreshes retain the editor and calendar DOM; errors clear friend annotations with a retry action. Friend schedules never enter browser catalog storage.
