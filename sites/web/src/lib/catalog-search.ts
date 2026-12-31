import { decodeSearchPage, searchRequest } from "./search.ts";
import type { FilterChoices, SearchOptions } from "./search.ts";
import { decodeRequirementNavigation } from "./gened-navigation.ts";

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
function isRow(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}
function field(row: unknown, key: string): string {
  if (!isRow(row)) return "";
  const value = row[key];
  return typeof value === "string" ? value : "";
}
function decodeGeneds(rows: unknown[]): FilterChoices["geneds"] {
  return decodeChoices(rows).map((choice, index) => {
    const row = rows[index];
    const parts = choice.name.split(":");
    const navigation = decodeRequirementNavigation(JSON.parse(field(row, "navigation") || "null"));
    const gened: FilterChoices["geneds"][number] = {
      id: choice.id,
      name: choice.name,
      college: field(row, "college")
        ? field(row, "college")
        : parts.length > 1
          ? parts[0].trim()
          : "Other",
      curriculum: field(row, "curriculum") || "Approved courses",
      category: field(row, "category")
        ? field(row, "category")
        : parts.length > 1
          ? parts.slice(1).join(":").trim()
          : choice.name,
      eligibilityTerm: field(row, "eligibility_term"),
    };
    if (navigation) gened.navigation = navigation;
    return gened;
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
  const geneds = decodeGeneds(
    await query(
      `SELECT id, coalesce(json_extract(payload_json, '$.name'), id) AS name,
        json_extract(payload_json, '$.college') AS college,
        json_extract(payload_json, '$.curriculum') AS curriculum,
        json_extract(payload_json, '$.category') AS category,
        json_extract(payload_json, '$.eligibility_term') AS eligibility_term,
        json_extract(payload_json, '$.navigation') AS navigation
       FROM catalog_geneds WHERE id NOT IN ('specific_sem','intermittent') ORDER BY name COLLATE NOCASE`,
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
