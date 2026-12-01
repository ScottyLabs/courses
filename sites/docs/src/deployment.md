# Deployment

Kennel builds `courses-web-api` and serves the app at `cmu.courses`. Frontend, `/api` and `/auth` share this origin. The separate `api.cmu.courses` service is legacy.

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

Each environment needs the catalog key and OIDC secrets. Keep the key out of frontend builds, Git and logs. CMU access requires verified university email claims from the identity provider.

## Catalog updates

Use the [indexing/publishing command](courses-index/distribution.md#build-and-publish). The publisher always verifies first, uploads six encrypted artifacts, then advances S3's `latest.json`. The manually dispatched **Scrape and Publish Catalog** workflow uses the same path. There is no periodic schedule configured in this repository.

All environments check the manifest on startup and every five minutes. New releases are verified, decrypted and activated atomically. No manifest commit or app deployment is needed for data updates. Failed background refreshes keep the working release; startup fails if the manifest is unreachable. Reload browser tabs to get a new client snapshot.

## App releases and checks

Push application changes to the target branch. Check both `kennel/build` and `kennel/deploy`; a successful build does not establish a healthy rollout.

```sh
python3 scripts/check_deployment.py https://cmu.courses
```

Also test real CMU sign-in, a saved schedule after reload, and sign-out. Anonymous checks cannot validate the identity provider.

## Backup and rollback

Back up personal data with SQLite's backup API, not a copy of the live database file:

```sh
python3 scripts/backup_users.py /path/to/users.sqlite /private/backups/users.sqlite
```

For app rollback, redeploy a known-good commit. For catalog rollback, restore a known-good manifest to `sqlite-releases/latest.json`, or set `CATALOG_MANIFEST_URL` to an immutable HTTPS copy. Retain old encrypted releases and their key. Do not restore an old personal database to roll back application code.

Startup failures: check persistent storage permissions, manifest reachability, matching catalog key, and OIDC discovery. A 403 after login usually means the issuer did not supply a verified CMU email.
