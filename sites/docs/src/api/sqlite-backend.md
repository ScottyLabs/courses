# SQLite backend

`courses-web-api` serves the Svelte app, authentication, JSON APIs and browser SQLite downloads on one origin. `courses-api` is a separate legacy service.

## Local development

```sh
collar dev shell
collar dev up
```

Open <http://localhost:5173>. The backend uses the latest S3 catalog by default; no local scrape is needed. OIDC settings and `CATALOG_ENCRYPTION_KEY` come from the development secrets.

An explicit `CATALOG_DIR=data/catalog` selects a local import and disables remote refresh. Older shells may still export this variable; unset it to return to S3.

## Catalog downloads

- Startup reads the remote latest manifest and installs a verified, decrypted generation under `catalogs/<release-id>/` beside the personal database.
- Running backends check every five minutes. A complete new generation replaces the active one atomically; failed refreshes retain the old one. Startup requires the manifest to be reachable.
- `/api/catalog/binary` serves public data when requested anonymously. `/api/catalog/member-binary` requires a valid session from the configured CMU sign-in provider; missing login returns 401. Email metadata does not add a second membership gate.
- Browser downloads are gzipped SQLite snapshots, opened in memory by a SQLite WASM worker. The active reader does not use an OPFS cache or HTTP fallback. Existing tabs receive updates on reload. Account changes dispose the member database.
- Catalog responses use `Cache-Control: private, no-store` and `Vary: Cookie`. The S3 encryption key never reaches the browser. Downloaded member bytes cannot be retracted.

The snapshots contain default rows and the three newest terms. JSON catalog routes read the full history. Ranked search stays within the browser snapshot; expanding a card's section view fetches historical offerings absent from that snapshot through the full-history JSON endpoint.

See [indexing and publishing](../courses-index/distribution.md) for building and uploading catalogs, and [catalog data](data.md) for their contents.

## Personal data

`USER_DB_PATH` defaults to `data/private/users.sqlite`; deployed services can use Kennel's `DATABASE_PATH`. It stores schedules, saved courses, profiles and friendships separately from the read-only catalogs. Personal data is never included in S3 releases or browser catalog downloads.

Keep this database on durable storage outside the static site. SQLite uses WAL; back up through SQLite's backup API. Sessions are in memory, so restarting requires sign-in again. See [personal API](user.md) and [deployment](../deployment.md).
