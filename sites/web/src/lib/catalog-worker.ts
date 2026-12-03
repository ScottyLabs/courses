/* eslint-disable unicorn/require-post-message-target-origin -- A dedicated worker posts to its parent, not a window origin. */
/// <reference lib="webworker" />
import init from "@sqlite.org/sqlite-wasm";
import type { Database } from "@sqlite.org/sqlite-wasm";
import fceIndex from "./sql/fce-compat.sql?raw";
import searchIndex from "./sql/search-index.sql?raw";

function prepareSearch(db: Database) {
  if (db.selectValue("SELECT 1 FROM sqlite_master WHERE name = 'catalog_search'") !== 1) {
    db.exec(
      searchIndex.replace(
        "CREATE VIRTUAL TABLE catalog_search",
        "CREATE VIRTUAL TABLE temp.catalog_search",
      ),
    );
  }
  if (db.selectValue("SELECT 1 FROM sqlite_master WHERE name = 'catalog_fce_aggregates'") !== 1)
    db.exec(fceIndex);
}
let database: Database | undefined;
async function handleMessage(
  event: MessageEvent<{
    id: number;
    bytes?: ArrayBuffer;
    sql?: string;
    bind?: (string | number)[];
  }>,
) {
  const { id, bytes, sql, bind } = event.data;
  try {
    if (bytes) {
      const sqlite = await init();
      const { capi, oo1, wasm } = sqlite;
      database = new oo1.DB(":memory:");
      const data = wasm.allocFromTypedArray(new Uint8Array(bytes));
      database.checkRc(
        capi.sqlite3_deserialize(
          database,
          "main",
          data,
          bytes.byteLength,
          bytes.byteLength,
          capi.SQLITE_DESERIALIZE_FREEONCLOSE | capi.SQLITE_DESERIALIZE_READONLY,
        ),
      );
      prepareSearch(database);
      self.postMessage({ id });
    } else {
      if (database === undefined || sql === undefined || sql === "")
        throw new Error("Catalog is not ready.");
      self.postMessage({ id, rows: database.selectObjects(sql, bind) });
    }
  } catch (issue) {
    self.postMessage({
      id,
      error: issue instanceof Error ? issue.message : "Catalog query failed.",
    });
  }
}
self.addEventListener("message", (event: Parameters<typeof handleMessage>[0]) => {
  void handleMessage(event);
});
