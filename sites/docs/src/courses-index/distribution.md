# Indexing and publishing

Run from the repository root inside `collar dev shell`. The input is the scraper's `exported/` directory.

## Build locally

```sh
RUSTC_WRAPPER= cargo run --release -p courses-index -- --import-catalog exported
python3 scripts/verify_catalog.py
```

Default output: `data/catalog/`. Use `--output PATH` to change it and pass the same path to the verifier with `--root PATH`.

## Build and publish

```sh
collar dev run -- secretspec --reason 'Publish CMU Courses catalog' run \
  -p openbao -P prod -S catalog_publish -- \
  env RUSTC_WRAPPER= cargo run --release -p courses-index -- \
  --import-catalog exported --publish
```

`--publish` builds the databases, then calls the publisher. The publisher **always verifies before any S3 upload**, including when called directly. Failed integrity, public-field exclusion, coverage or gzip checks abort publication. This checks the generated data; review the scraper's failure count separately.

The publishing scope supplies `CATALOG_ENCRYPTION_KEY` and `CDN_*` credentials. The project shell includes Python, boto3 and cryptography. Outside it, install `scripts/publish-requirements.txt`; `CATALOG_PUBLISH_PYTHON` selects another interpreter.

To upload an existing build without rebuilding, use `python3 scripts/publish_catalog.py --root data/catalog` in the same scoped environment. It runs the same verification.

## Files and updates

- `public.sqlite`, `member.sqlite`: full history for the backend.
- `public-browser.sqlite`, `member-browser.sqlite`, and their `.gz` files: default rows and the three newest terms for browsers.
- `report.json`, `inventory.json`: local counts, warnings and source inventory; not uploaded.

Publishing encrypts the six database artifacts under `s3://cdn-courses/sqlite-releases/<release-id>/`. Only after all uploads succeed does it update `sqlite-releases/latest.json`. `deployments/catalog.json` is a local release record; committing it is unnecessary for activation.

Development and production check the remote manifest on startup and every five minutes. They verify/decrypt new releases and switch atomically; failed refreshes keep the working data. Existing browser tabs pick up new data on reload. Member downloads require verified CMU sign-in. Personal user databases are never uploaded.

The SQLite importer currently reads Stellic course, section and program exports. It does not import the FCE CSV, LDAP output or downloaded syllabi; those remain separate inputs to older code paths.
