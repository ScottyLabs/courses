# Architecture decisions

The old design notes described several unimplemented or replaced approaches. The [architecture guide](../architecture.md) now documents the running system; previous proposals remain in Git history.

Current implementation boundaries:

- Build public/member SQLite catalogs independently from scraping.
- Publish verified, encrypted generations separately from application deployments.
- Query browser snapshots through the typed reader and a SQLite WASM worker.
- Share ranked-search SQL between browser and Rust API.
- Keep personal data in a separate persistent server database, with authenticated writes.

See [catalog data](../api/data.md), [search projections](../api/search-index.md), and [personal data](../api/user.md) for the concrete contracts.
