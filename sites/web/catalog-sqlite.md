# Browser catalog reader

The maintained documentation is in `sites/docs`:

- [Frontend and worker lifecycle](../docs/src/frontend.md)
- [Ranked search and filters](../docs/src/api/search.md)
- [SQLite downloads and access](../docs/src/api/sqlite-backend.md)
- [Development and validation](../docs/src/development.md)

Use the typed exports from `$lib/catalog-sqlite` for browser reads. `searchCourses` is the ranked search interface used by course screens; `listCourses` remains a simpler listing interface. Raw SQL values must use bindings. Catalog snapshots are downloaded at runtime and opened by `catalog-worker.ts`; do not bundle a database into static assets.
