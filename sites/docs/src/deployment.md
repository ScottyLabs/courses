# Deployment

Kennel builds `courses-web-api` and serves the app at `cmu.courses`. Frontend, `/api` and `/auth` share this origin. The separate `api.cmu.courses` service is legacy. Documentation is built from `sites/docs` and served at [docs.cmu.courses](https://docs.cmu.courses).

## Runtime configuration

| Setting | Purpose |
| -- | -- |
| `PORT`, `APP_URL` | Kennel supplies the port and exact browser origin |
| `DATABASE_PATH` | Kennel's persistent personal SQLite database |
| `USER_DB_PATH` | Optional override for the personal database |
| `CATALOG_ENCRYPTION_KEY` | Server-only base64 AES-256 key; must match the publisher |
| `CATALOG_MANIFEST_URL` | Optional HTTPS manifest override; defaults to `https://cdn.scottylabs.org/courses/sqlite-releases/latest.json` |
| `CATALOG_DIR` | Explicit local catalog override; disables S3 downloads and polling |
| `KEYCLOAK_URL`, `KEYCLOAK_REALM`, `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET` | OIDC configuration |
| `OAUTH_RELAY_URL` | Ricochet callback relay |
| `STATIC_DIR` | Built frontend; set by the Nix wrapper |

Each environment needs the catalog key and OIDC secrets. Keep the key out of frontend builds, Git, and logs. Every valid session from the configured CMU OIDC provider grants member access. Configure the provider/client to admit the intended audience; the app does not check email domains or `email_verified`.

## Catalog updates

Use the [indexing/publishing command](courses-index/distribution.md#build-and-publish). The publisher always verifies first, uploads six encrypted artifacts, then advances S3's `latest.json`. The manually dispatched **Scrape and Publish Catalog** workflow uses the same path. There is no periodic schedule configured in this repository.

All environments check the manifest on startup and every five minutes. New releases are verified, decrypted and activated atomically. No manifest commit or app deployment is needed for data updates. Failed background refreshes keep the working release; startup fails if the manifest is unreachable. Reload browser tabs to get a new client snapshot.

## App releases and checks

Push application changes to a branch and open a PR for a preview. Rebase onto current `main` and use a rebase/fast-forward merge for a linear history. Merging into `main` triggers the production rollout. Catalog publication is separate from this application release.

Use Collar to inspect the actual URLs and status rather than inferring deployment health from a successful build:

```sh
collar pr checks 26 --json
collar kennel status 26 --json
collar kennel logs 26 --tail 50 --json
```

Replace `26` with the PR number. Kennel previews use `courses-<target>-pr-<number>.scottylabs.net`, with targets `web-api` and `docs`. A configured URL is not evidence that the target deployed; check the reported commit and health. Previews are removed when their PR closes.

The shared CI runs flake checks, including platform development shells, plus Forgejo checks. Branch protection also requires approvals and deployment health. Check `nixbot/nix-eval`, `nixbot/nix-build`, `CI / checks*`, and `kennel/deploy`.

The legacy `api.cmu.courses` deployment has been retired. Its `catalog.bin` artifact is no longer published; declaring that target would block the current site's rollout when its startup download fails. The legacy crate remains in the repository for reference and local use.

Platform builder connection errors belong to the ScottyLabs build-farm maintainers; application startup errors require checking the target's runtime configuration. See the [Kennel deployment guide](https://docs.kennel.scottylabs.org/guides/deploying/), [CI guide](https://docs.kennel.scottylabs.org/guides/ci/), and [preview guide](https://docs.kennel.scottylabs.org/guides/previews/).

After a production rollout, run:

```sh
python3 scripts/check_deployment.py https://cmu.courses
```

Also test real CMU sign-in, saved-course persistence after reload, and sign-out. When changing the schedule API, validate saved schedules through its endpoints. Anonymous checks cannot validate the identity provider.

The probe identifies itself as `CMUCourses-DeploymentCheck/1.0` and checks health, latest-term public course coverage, anonymous field redaction, member/personal route restrictions (including friend schedule reads), and the public SQLite hash. A passing anonymous probe does not establish the deployed commit or private database schema version.

### Verification on December 14, 2026

The expanded anonymous probe passed against `https://cmu.courses`, including 401 JSON responses from `/api/profile/schedule-sharing` and `/api/friend-schedules`. The production `/schedules` page rendered its signed-out sign-in prompt. Python's default User-Agent received a 403 from the health endpoint; the explicit deployment-check User-Agent received 200.

The local fixture suite covers a schema-v3 database opening as v4 without changing existing schedules, revisions, token links, saved stars, repeated semester history, private finals imports, profiles, friendships, or invitations. It verifies that the upgrade grants no schedule sharing by default and that new sharing relations support cascade cleanup. These fixture results do not verify the live database migration.

Rollout revision/health inspection through `collar kennel status main --json` remains blocked by a missing Collar SSO session. Restore access with `collar auth login`, then confirm the deployed revision and private schema migration through authorized operational access. Real CMU sign-in and multi-account checks remain outstanding; do not seed fixture identities into production.

## Backup and rollback

Back up personal data with SQLite's backup API, not a copy of the live database file:

```sh
python3 scripts/backup_users.py /path/to/users.sqlite /private/backups/users.sqlite
```

For app rollback, redeploy a known-good commit. For catalog rollback, restore a known-good manifest to `sqlite-releases/latest.json`, or set `CATALOG_MANIFEST_URL` to an immutable HTTPS copy. Retain old encrypted releases and their key. Do not restore an old personal database to roll back application code.

Startup failures: check persistent storage permissions, manifest reachability, matching catalog key, and OIDC discovery. A 403 on a mutation can mean its Origin does not match APP_URL. For sign-in failures, check issuer/client configuration, callback origin, and session state. Inspect the response message and server logs.
