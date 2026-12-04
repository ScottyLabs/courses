import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { createCatalogReader } from "../src/lib/catalog-reader.ts";
import { isSearchSort, readSearchUrl, searchRequest, writeSearchUrl } from "../src/lib/search.ts";
import type { SearchOptions } from "../src/lib/search.ts";

const sql = readFileSync(new URL("../src/lib/sql/course-search.sql", import.meta.url), "utf8");
const index = readFileSync(new URL("../src/lib/sql/search-index.sql", import.meta.url), "utf8");
import fixture from "./fixtures/search.json" with { type: "json" };
function catalog(legacy = false) {
  const db = new DatabaseSync(":memory:");
  db.exec(`CREATE TABLE catalog_courses(term_id TEXT, code TEXT, name TEXT, description TEXT, department TEXT,
    level INTEGER, units REAL, offered_in TEXT, payload_json TEXT, PRIMARY KEY(term_id,code));
    CREATE TABLE catalog_fces(course_code TEXT, term_id TEXT, payload_json TEXT);
    CREATE TABLE catalog_geneds(id TEXT, payload_json TEXT);`);
  for (const course of fixture.courses) {
    const payload = {
      ...course,
      pagerank: legacy ? undefined : course.pagerank,
      offered_terms: ["F26"],
      prerequisites: "",
      corequisites: [],
      // A public search must never decode these fields, even with an over-permissive provider.
      fce: { overall_course: 4, hrs_per_week: 12 },
      instructors: ["Private instructor"],
      sections: [{ meetings: [{ location: "Private room" }] }],
    };
    for (const term of ["", "F26"])
      db.prepare("INSERT INTO catalog_courses VALUES(?,?,?,?,?,?,?,?,?)").run(
        term,
        course.code,
        course.name,
        course.description,
        course.department,
        course.level,
        course.units,
        course.offered_in,
        JSON.stringify(payload),
      );
  }
  db.exec(index);
  db.exec(readFileSync(new URL("../src/lib/sql/fce-compat.sql", import.meta.url), "utf8"));
  if (!legacy)
    for (const row of fixture.aggregates)
      db.prepare("INSERT INTO catalog_fce_aggregates VALUES(?,?,?,?,?,?)").run(...row);
  const calls: string[] = [];
  const query = (audience: string) => (statement: string, bind: (string | number)[]) => {
    calls.push(audience);
    return Promise.resolve(db.prepare(statement).all(...bind));
  };
  return { db, calls, reader: createCatalogReader(query("public"), query("member"), sql) };
}
function toOptions(params: Partial<Record<string, string>>, member = false): SearchOptions {
  const sort = params.sort ?? "relevance";
  if (!isSearchSort(sort)) throw new TypeError("Invalid fixture sort.");
  return {
    audience: member ? "member" : "public",
    search: params.search,
    sort,
    department: params.department,
    level: params.level,
    minUnits: params.min_units,
    maxUnits: params.max_units,
    minFce: params.min_fce,
    maxFce: params.max_fce,
    offeredIn: params.offered_in,
    gened: params.gened,
    fceSemesters: params.fce_semesters,
    fceSeasons: params.fce_seasons,
    ...(params.codes === undefined ? {} : { codes: params.codes ? params.codes.split(",") : [] }),
    ...(params.page === undefined ? {} : { page: Number(params.page) }),
    ...(params.page_size === undefined ? {} : { pageSize: Number(params.page_size) }),
  };
}

void test("browser search runs the shared API/browser ranking, filters and pagination cases", async () => {
  const { db, reader } = catalog();
  try {
    await Promise.all(
      fixture.cases.map(async (item) => {
        const page = await reader.searchCourses(toOptions(item.params, item.member ?? false));
        const label = JSON.stringify(item.params);
        if (item.codes)
          assert.deepEqual(
            page.items.map((course) => course.code),
            item.codes,
            label,
          );
        if (item.first !== undefined) assert.equal(page.items[0]?.code, item.first, label);
        if (item.total !== undefined) assert.equal(page.total, item.total, label);
        if (item.rating !== undefined)
          assert.equal(page.items[0]?.overallCourse, item.rating, label);
        if (item.hours !== undefined) assert.equal(page.items[0]?.hoursPerWeek, item.hours, label);
        if (item.member !== true)
          for (const course of page.items) {
            assert.equal(course.overallCourse, null);
            assert.equal(course.hoursPerWeek, null);
            assert.deepEqual(course.instructors, []);
            assert.deepEqual(course.locations, []);
          }
      }),
    );
    const first = await reader.searchCourses({ pageSize: 2 });
    const second = await reader.searchCourses({ pageSize: 2, page: first.nextPage! });
    assert.equal(new Set([...first.items, ...second.items].map((course) => course.code)).size, 4);
  } finally {
    db.close();
  }
});

void test("old snapshots retain search and default FCE summaries without inventing PageRank or history", async () => {
  const { db, reader } = catalog(true);
  try {
    const result = await reader.searchCourses({ search: "systems", audience: "member" });
    assert.equal(result.total, 4);
    assert.equal(result.pagerankAvailable, false);
    assert.equal(result.fceHistoryAvailable, false);
    assert.equal(result.items[0].overallCourse, 4);
    const custom = await reader.searchCourses({
      audience: "member",
      fceSemesters: "2",
      sort: "fce-desc",
    });
    assert.ok(custom.items.every((course) => course.overallCourse === null));
  } finally {
    db.close();
  }
});

void test("invalid queries and public FCE access fail before any SQL; abort cannot publish results", async () => {
  const { db, reader, calls } = catalog();
  try {
    const invalid: SearchOptions[] = [
      { minFce: "4" },
      { maxFce: "4" },
      { sort: "hours-asc" },
      { minUnits: "12", maxUnits: "9" },
      { level: "500.1" },
      { page: 0 },
      { pageSize: 101 },
      { search: "x".repeat(257) },
      { fceSeasons: "FF" },
      { codes: ["15-100') OR 1=1"] },
    ];
    await Promise.all(invalid.map((value) => assert.rejects(reader.searchCourses(value))));
    // @ts-expect-error Exercise untyped callers at the runtime boundary.
    await assert.rejects(reader.searchCourses({ sort: "constructor" }));
    assert.deepEqual(calls, []);
    const controller = new AbortController();
    controller.abort();
    await assert.rejects(reader.searchCourses({ signal: controller.signal }), {
      name: "AbortError",
    });
    assert.deepEqual(calls, []);
  } finally {
    db.close();
  }
});

void test("URLs retain zero bounds, empty seasons, saved scope and pagination", () => {
  const url = new URLSearchParams(
    "q=systems&level=0&minFce=0&fceSeasons=&show=saved&page=2&sort=units-desc",
  );
  const state = readSearchUrl(url);
  assert.deepEqual(readSearchUrl(writeSearchUrl(state)), state);
  const request = searchRequest({
    ...state.filters,
    search: state.search,
    sort: state.sort,
    audience: "member",
  });
  assert.equal(request.min_fce, 0);
  assert.equal(request.level, 0);
  assert.deepEqual(request.fce_seasons, []);
});

void test("FCE range filters use the materialized window rating index", () => {
  const { db } = catalog();
  try {
    const plan = db
      .prepare(`EXPLAIN QUERY PLAN ${sql}`)
      .all(
        JSON.stringify(
          searchRequest({ audience: "member", minFce: "3", maxFce: "4", fceSemesters: "2" }),
        ),
      );
    assert.ok(
      plan.some((row) =>
        /SEARCH catalog_fce_aggregates USING INDEX fce_rating_window.*rating>\? AND rating<\?/u.test(
          String(row.detail),
        ),
      ),
      JSON.stringify(plan),
    );
  } finally {
    db.close();
  }
});

void test("department names come from the index while filter IDs keep the numeric prefix", async () => {
  const { db, reader } = catalog();
  try {
    db.exec(`UPDATE catalog_courses SET department='Computer Science',
      payload_json=json_set(payload_json,'$.department','Computer Science','$.department_code','15')
      WHERE substr(code,1,2)='15';`);
    const choices = await reader.listSearchFilters();
    assert.ok(
      choices.departments.some(
        (choice) => choice.id === "15" && choice.name === "Computer Science",
      ),
    );
    assert.equal((await reader.searchCourses({ department: "15" })).total, 3);
    assert.equal((await reader.searchCourses({ department: "Computer Science" })).total, 3);
  } finally {
    db.close();
  }
});

void test("the public department lookup is authoritative and includes departments without course rows", async () => {
  const { db, reader } = catalog();
  try {
    db.exec(
      "CREATE TABLE catalog_departments(code TEXT PRIMARY KEY,name TEXT NOT NULL); INSERT INTO catalog_departments VALUES('15','Computer Science'),('37','Qatar Campus-Wide Studies');",
    );
    assert.deepEqual((await reader.listSearchFilters()).departments, [
      { id: "15", name: "Computer Science" },
      { id: "37", name: "Qatar Campus-Wide Studies" },
    ]);
  } finally {
    db.close();
  }
});

void test("GenEd IDs filter both audiences independently of display labels and combine with units", async () => {
  const { db, reader } = catalog();
  try {
    db.prepare("INSERT INTO catalog_geneds VALUES(?,?)").run(
      "scs:breadth-1",
      JSON.stringify({ name: "SCS: Cognition, Choice and Behavior" }),
    );
    db.exec(`UPDATE catalog_courses
      SET payload_json=json_set(payload_json,'$.gened_tags',json('["scs:breadth-1"]'))
      WHERE code='15-200'`);
    assert.deepEqual((await reader.listSearchFilters()).geneds, [
      {
        id: "scs:breadth-1",
        name: "SCS: Cognition, Choice and Behavior",
        college: "SCS",
        curriculum: "Approved courses",
        category: "Cognition, Choice and Behavior",
        eligibilityTerm: "",
      },
    ]);
    await Promise.all(
      (["public", "member"] as const).map(async (audience) => {
        const result = await reader.searchCourses({ gened: "scs:breadth-1", audience });
        assert.deepEqual(
          result.items.map(({ code }) => code),
          ["15-200"],
        );
        assert.equal(
          (await reader.searchCourses({ gened: "scs:breadth-1", maxUnits: "9", audience })).total,
          0,
        );
      }),
    );
  } finally {
    db.close();
  }
});
