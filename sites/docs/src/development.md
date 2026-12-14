# Development

Run commands from the repository root unless a different directory is shown.

## Setup

Install Lix and configure the ScottyLabs binary cache using the [Kennel local development guide](https://docs.kennel.scottylabs.org/guides/local-development/#installing-nix). Install Collar if it is not already available:

```sh
nix profile install 'git+https://git.cmu.dev/ScottyLabs/collar#collar'
git clone ssh://forgejo@git.cmu.dev/ScottyLabs/courses.git
cd courses
collar auth login
collar auth bao login
collar dev shell
```

OpenBao access requires membership in the [CMU Courses team](https://git.cmu.dev/ScottyLabs/governance#joining-a-team). `nix develop` can bootstrap the project shell, which includes Collar. The shell supplies the pinned Rust, Deno, Python, and documentation tools.

## Run the app

```sh
collar dev up
```

Open <http://localhost:5173>. Vite proxies `/api` and `/auth` to `courses-web-api` on port 3002. The configured processes also start PostgreSQL and the Ricochet callback relay; the web app stores personal records in SQLite. The frontend origin and `APP_URL` must match, including the port, for sign-in and mutations to work.

Development secrets supply OIDC configuration and `CATALOG_ENCRYPTION_KEY`. The backend downloads the latest encrypted catalog release from the CDN; a local scrape and S3 write credentials are unnecessary. It caches verified generations beside `data/private/users.sqlite` and polls for updates every five minutes.

```sh
collar dev status
collar dev logs web-api --tail 50
collar dev down
```

Use `collar dev logs web --tail 50` for frontend errors. If startup fails, check the catalog manifest, decryption key, and OIDC discovery. A validated session from the configured CMU OIDC provider grants member access. Inspect `/auth/status` and `/api/me` for session failures; optional email metadata is not a separate gate.

To use a locally built catalog, explicitly set `CATALOG_DIR` to the build directory in the backend process environment. This disables remote downloads and polling. Unset it to return to CDN releases. See [indexing and publishing](courses-index/distribution.md).

## Checks

Inside the project shell:

```sh
cargo test -p courses-web-api -p courses-index -p courses-scraper
deno test -A --config sites/web/deno.json sites/web/tests
cd sites/web
deno task check
deno task build
```

Run `collar check --all` from the root for the repository checks. `python3 scripts/verify_catalog.py` checks a generated local catalog; it requires an existing build and is part of publication as well.

Search tests share fixtures between Rust and the browser reader. Test real sign-in and signed-out behavior manually when changing authentication. Use separate accounts for ownership and friendship checks.

## Preview builds and documentation

```sh
cd sites/web
deno task build
deno task preview
```

The Vite preview server normally uses port 4173 and does not provide the development API/auth proxy. Use `collar dev up` for sign-in testing. Deployed builds serve the UI and API together through the Rust service.

Build the documentation from the root:

```sh
zensical build --strict -f sites/docs/zensical.toml
```

Edit `sites/docs/src/`, and keep the [feature status](features.md) and endpoint descriptions aligned with the code. Rebase branches onto `main` and use a rebase/fast-forward merge to keep history linear.

## Profile verification

Use `/profile/saved` signed out to exercise local saves and filters, then sign in to explicitly import them. Add a course in two semesters under `/profile/completed`; remove one occurrence and confirm the other and its star remain. With two CMU accounts, send/accept a request, opt both into sharing, revoke one opt-in, and verify the intersection disappears on refresh. Test permanent add links across sign-in, direct links, and reloads. Check legacy token redemption, expiry, replacement, and revocation through the compatibility API. The finals interface remains a separate unfinished milestone.

`cargo test -p courses-web-api` includes profile HTTP tests through the real OIDC and cookie middleware with test-only signed sessions; there is no production seed endpoint or identity override. These tests cover missing/expired/forged credentials, Origin checks, two-user isolation, repeated terms, and mutual consent. Browser sign-in still requires the configured CMU issuer and relay. Test frontend error states using failed API requests and check both themes at mobile and desktop widths.

The suite also upgrades an isolated schema-v3 private database to v4, reopens it, and verifies record preservation, no implicit schedule sharing, and cleanup of sharing relations after schedule/friendship deletion. It never opens the development or production personal database.

## Schedule verification

At `/schedules`, create two fixture-account schedules, search by course code/name with the keyboard, select lecture and recitation sections, and wait for the Saved status. Reopen by `?id=`, switch schedules, use Edit name to rename, change semesters, and delete. Changes autosave, and switching schedules or navigating within the app flushes pending writes first; changing semesters clears course selections after confirmation. Check a course with TBA times, overlapping meetings, and weekend meetings at desktop and mobile widths in both themes. Resize the desktop sidebar by dragging its divider or focusing it and using the arrow keys, Home, or End; its width is remembered in this browser. Collapse and expand a course's section choices without changing the selections. The calendar scrolls horizontally with keyboard focus on small screens.

Edit the same schedule in two tabs to force a stale revision. The losing tab must retain its draft, offer a JSON download, and require explicit confirmation before loading the latest saved version. Generate a link and open `/schedules?share=TOKEN` signed out: it has no editing controls or member-only course details. Make another edit, wait for autosave, refresh the shared view, revoke the link, and verify it becomes unavailable. Friendship alone must not expose private schedules; only explicit primary sharing or an independent token link grants access. Use fixture accounts rather than seeding the real database. The HTTP schedule tests use signed sessions through the same OIDC/cookie middleware as the profile tests.

Autosave verification: delay a save response, make another edit before it returns, and confirm the latest edit remains visible and the next write uses the new revision. Simulate a failed save and retry it; simulate a 409 and confirm autosaving pauses until the latest saved version is explicitly loaded. Check that rename focus, collapsed section choices, and the calendar DOM remain in place across saves, and that selecting sections does not fetch unchanged offerings again. Share sits at the right of the Add course row and automatically generates or reuses a link when opened. The sidebar shows section labels, meeting days, and times in compact selectable rows, with additional details in their labels/tooltips.

For friends-only scheduling, use fixture Alice, Bob, and an unrelated third account. Before opt-in, Bob must see no schedule. Select Alice's primary schedule, accept their friendship, and check Bob's course search and section annotations for that semester. Switch Alice's primary and verify only its choices appear. Hide Alice's schedule from Bob in Friends: the friendship remains, Bob's next refresh shows no annotations, and Alice still sees any primary Bob shared. Restore visibility, disable sharing, change terms, delete the primary, and remove/recreate the friendship. Each must enforce the current permission on the server. Verify settings survive restart and token links continue working independently. Test focus/visibility refresh, keyboard controls, mobile/desktop and both themes; never seed these fixture accounts into the real database.
