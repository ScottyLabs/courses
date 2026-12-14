# Personal data and consent

Except for read-only schedule share links, endpoints below require a valid session from the configured CMU sign-in provider. Every mutation requires an exact `Origin` matching `APP_URL`. JSON errors use `{ "message": "..." }`; 401 means no session, 403 means a disallowed request origin, 404 means no accessible record, and 409 means a stale schedule revision. The request body limit is 128 KiB.

## Storage and authentication

`USER_DB_PATH` overrides `DATABASE_PATH`; otherwise local development uses `data/private/users.sqlite`. Kennel provisions `DATABASE_PATH` when `scottylabs.sqlite.enable` is set. SQLite uses WAL, a five-second busy timeout and a process mutex for personal writes. The current server is intended for one service instance per personal database.

Ownership keys are the OIDC subject, never a browser-supplied user ID. A validated session from the configured CMU sign-in provider establishes membership. The app does not add an email-domain or `email_verified` check; the provider controls admission. Project groups control administrative capabilities. The profile directory uses the issuer's email local part when present, then preferred username, then subject. UserInfo metadata is used only when its subject matches the ID token. Verified sign-ins register/update the profile directory. Search covers users of this site, not the university-wide directory; historical users become searchable after their next session refresh.

Sessions are currently in memory and expire after one hour of inactivity. Restart requires signing in again but does not remove saved data. OIDC callback state is handled by the existing relay flow. Production cookies are Secure and SameSite=Lax.

## Schedules

| Endpoint | Behavior |
| -- | -- |
| `GET /api/schedules` | List the caller's schedules |
| `POST /api/schedules` | Create `{name, term_id}` with empty items and revision 1 |
| `PUT /api/schedules/{id}` | Replace name, term, items and optional program_id with matching revision |
| `DELETE /api/schedules/{id}` | Delete an owned schedule |
| `POST /api/schedules/{id}/share` | Create/reuse an unguessable read-only share token |
| `DELETE /api/schedules/{id}/share` | Revoke the token |
| `GET /api/shared-schedules/{token}` | Public read-only name, term and course/section IDs; no owner or restricted course fields |

Items are `{course_code, section_ids}`. Each course and section must belong to the term. Names are 1-120 characters; schedules allow at most 50 courses and 20 section IDs per course. Stale saves return 409; reload the saved version before editing again. The browser builder at `/schedules` requires sign-in and keeps unsaved edits in memory. It uses `?id=` to reopen owned schedules and `?share=` for read-only links. On a 409, edits remain available to download before explicitly loading the latest saved version. Edits autosave after a short pause, with serialized revisioned writes that preserve newer edits during a request. Switching schedules, sharing, and in-app navigation flush pending changes first; failed saves keep the draft visible with a retry action. Reloading or closing the tab while changes are pending uses the browser's unsaved-change prompt. Names become editable through the Edit name action. Ordinary saves preserve the editor, section panel state, and loaded course offerings. Sharing exposes the saved version; later saves update that view. Revoking or deleting makes the link unavailable. Friend relationships and course-history sharing consent alone grant no schedule access. Friends-only schedule sharing is a separate explicit opt-in, described below.

## Friends-only primary schedules

| Endpoint | Behavior |
| -- | -- |
| `GET /api/profile/schedule-sharing` | Caller's `{schedule_id}` or null |
| `PUT /api/schedules/{id}/friend-sharing` | `{enabled: boolean}` selects this owned schedule as the one primary, or disables it if still selected; returns `{schedule_id}` |
| `GET /api/friend-schedules?term=F26` | Accepted friends' explicitly selected primary schedules for this term, excluding owners who hid their schedule from the caller |
| `PUT /api/profile/friends/{id}/schedule-visibility` | `{hidden: boolean}` hides/restores the caller's primary schedule from this accepted friend; returns `{hidden}` |

There is at most one primary schedule per owner across all semesters. Selecting another atomically replaces the previous selection. Deleting the primary schedule clears the selection. Autosaved edits update the shared course and section choices. Disabling an old primary in a stale tab does not disable its replacement. Sharing defaults off for all existing users.

Friend schedule reads return only `{friend_id, name, items}`, where `friend_id` identifies the caller's friendship and items contain course codes and selected section IDs. No owner subject, schedule ID, name, revision, program, or token is returned. Course-history sharing opt-ins are independent; the viewer does not need to share their own schedule. `GET /api/profile/friends` includes `schedule_hidden`, the caller's directional setting for each friendship. Hiding a schedule does not hide the other person's schedule from the caller or remove the friendship. Requests and unrelated users have no access. Removing a friendship immediately removes this access and clears its exclusion records. Settings persist in the private user database.

Token link sharing remains available for any owned schedule and is independent of the single primary selection and per-friend exclusions. Anyone holding an unrevoked link can still use that link. The builder refreshes friend annotations on focus, visibility return, and every 30 seconds while visible; failed reads clear stale annotations and offer retry.

## Saved courses and history

`GET /api/profile/courses?status=saved|taking|taken` lists one category. History rows include `term_id`. `PUT /api/profile/courses/{code}` takes `{status, term_id?}`; `DELETE` takes those fields as query parameters. History requires a term in which the course exists. Saved stars are independent of history, so removing a star never deletes a taken-course record.

The frontend exposes `/profile/saved`, `/profile/current`, and `/profile/completed`. A course may occur in both history categories, and repeated courses in different terms are independent records. Adding is idempotent. Deleting a course requires the exact status and semester and affects only the caller. Missing catalog offerings return a placeholder with `catalog_unavailable: true`, the original code and term, and an unavailable title; the private record remains removable. These records contain no grades or completeness declaration and do not establish prerequisite fulfillment or an official transcript.

## Friends

| Endpoint | Behavior |
| -- | -- |
| `GET /api/profile/friend-link` | Return the caller's permanent `{url}` shortcut using their server-derived Andrew ID |
| `GET /api/profile/friends/search?q=...` | Fuzzy lookup by name or Andrew ID; at least two alphanumeric characters, at most eight results |
| `GET /api/profile/friends` | Accepted friends plus incoming/outgoing requests |
| `POST /api/profile/friends` | `{andrew_id}` creates a pending request |
| `POST /api/profile/friends/{id}/accept` | Only the recipient can accept |
| `DELETE /api/profile/friends/{id}` | Either participant can decline/cancel/remove |
| `POST /api/profile/friend-invites` | Return `{id, url}` for a seven-day, single-use `/profile/friends?invite=...` link; replaces the owner's previous link |
| `POST /api/profile/friend-invites/{token}/redeem` | Explicit signed-in acceptance, consumed transactionally |
| `DELETE /api/profile/friend-invites/{token}` | Owner revokes an invite |
| `GET /api/profile/friend-visibility` | Read the caller's `{share_courses: boolean}` preference |
| `PUT /api/profile/friend-visibility` | `{share_courses: boolean}` changes explicit history-sharing consent |

Friend search requires a validated CMU session. Queries need at least two alphanumeric characters and allow at most 80 characters and eight words. Results contain only `{andrew_id, name, status}`, where status is null, `accepted`, `incoming`, or `outgoing` relative to the caller. The caller is excluded. Exact IDs rank first, followed by partial names/IDs and small spelling or transposition errors. Duplicate names are distinguished by Andrew ID. No subject IDs, contact details, courses, or sharing preferences are returned. Selecting a result still uses the existing exact-ID friend-request endpoint.

The website shares permanent `?add=andrewid` shortcuts. GET does not create a relationship; the signed-in visitor submits an ordinary request and the recipient accepts it. The query identifies the intended recipient, never the caller. The token invitation endpoints remain for compatibility with previously issued seven-day, single-use links.

Friend acceptance alone discloses no history. Shared courses are the intersection of both users' taking/taken records in the same term and are returned only when **both** users opted in. Removing a friendship immediately removes that access. Schedules require an explicit friends-only primary selection or a separately created token link; friendship alone does not grant schedule access.

## Finals import

`POST /api/finals/import?term=S27` accepts one multipart field named `calendar`, a UTF-8 `.ics` file up to 120 KiB. Imports are private and keyed by owner and term. `GET /api/finals?term=S27&courses=15-122,21-127` supports an optional course filter. `DELETE /api/finals/import?term=S27` removes only the caller's import for that term.

The parser keeps final-exam events with recognizable course codes in the selected term's catalog. Unrelated events are discarded. UTC and IANA `TZID` timestamps are supported; floating times default to America/New_York. Ambiguous local times, invalid durations, recurring final events and dates in a different term are rejected. A failed or empty import preserves the previous import. Original calendars and unrelated events are not retained.

The current frontend has no connected finals page. The API does not provide an authoritative university-wide finals feed or infer finals from weekly class times.
