import { decodeSearchPage, searchRequest } from "./search.ts";
import type { FilterChoices, SearchOptions } from "./search.ts";

type Query = (sql: string, bind: (string | number)[]) => Promise<unknown[]>;
function decodeChoices(rows: unknown[]): FilterChoices["departments"] {
  return rows.map((row) => {
    if (
      typeof row !== "object" ||
      row === null ||
      !("id" in row) ||
      typeof row.id !== "string" ||
      !("name" in row) ||
      typeof row.name !== "string"
    )
      throw new TypeError("Invalid filter choices.");
    return { id: row.id, name: row.name };
  });
}
async function readFilters(query: Query, signal?: AbortSignal): Promise<FilterChoices> {
  signal?.throwIfAborted();
  const lookup = await query(
    "SELECT name FROM sqlite_master WHERE type='table' AND name='catalog_departments'",
    [],
  );
  const departments = decodeChoices(
    await query(
      lookup.length > 0
        ? "SELECT code AS id, name FROM catalog_departments ORDER BY name COLLATE NOCASE, code"
        : "SELECT DISTINCT coalesce(json_extract(payload_json, '$.department_code'), department) AS id, department AS name FROM catalog_courses WHERE term_id = '' AND department != '' ORDER BY department COLLATE NOCASE",
      [],
    ),
  );
  const geneds = decodeChoices(
    await query(
      "SELECT id, coalesce(json_extract(payload_json, '$.name'), id) AS name FROM catalog_geneds ORDER BY name COLLATE NOCASE",
      [],
    ),
  );
  signal?.throwIfAborted();
  return { departments, geneds };
}
export function createSearchReader(queryPublic: Query, queryMember: Query, searchSql: string) {
  return {
    searchCourses: async (options: SearchOptions = {}) => {
      const request = searchRequest(options);
      if (!searchSql) throw new Error("The catalog search query is unavailable.");
      options.signal?.throwIfAborted();
      const rows = await (request.member ? queryMember : queryPublic)(searchSql, [
        JSON.stringify(request),
      ]);
      options.signal?.throwIfAborted();
      const row = rows[0];
      if (
        typeof row !== "object" ||
        row === null ||
        !("result" in row) ||
        typeof row.result !== "string"
      )
        throw new TypeError("Invalid search response.");
      return decodeSearchPage(JSON.parse(row.result), request.member);
    },
    listSearchFilters: (signal?: AbortSignal) => readFilters(queryPublic, signal),
  };
}
