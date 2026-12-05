import assert from "node:assert/strict";
import { DatabaseSync } from "node:sqlite";
import { test } from "node:test";
import { createCatalogReader } from "../src/lib/catalog-reader.ts";
import { createInstructorReader } from "../src/lib/instructor-details.ts";

function seedTeachingAssignments(db: DatabaseSync) {
  const insert = db.prepare("INSERT INTO catalog_courses VALUES(?,?,?,?,?,?)");
  for (const term of ["", "S26", "F26"]) {
    insert.run(
      "15-100",
      "Computing",
      "Computer Science",
      4.1,
      term,
      JSON.stringify({
        code: "15-100",
        name: "Computing",
        sections: [
          {
            id: "A",
            instructors: ["Ada Lovelace"],
            meetings: [{ days: ["M"], location: "GHC 1" }],
          },
          { id: "B", instructors: ["Someone Else"], meetings: [] },
        ],
      }),
    );
  }
  insert.run("21-100", "Other course", "Mathematics", 5, "", "{}");
}

void test("instructor detail keeps courses distinct and attributes sections to the selected instructor", async () => {
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(
      `CREATE TABLE catalog_instructors(id TEXT, name TEXT, department TEXT, payload_json TEXT);
      CREATE TABLE catalog_courses(code TEXT, name TEXT, department TEXT, overall_course REAL, term_id TEXT, payload_json TEXT);`,
    );
    db.prepare("INSERT INTO catalog_instructors VALUES(?,?,?,?)").run(
      "ada",
      "Ada Lovelace",
      null,
      JSON.stringify({ courses: ["15-100"] }),
    );
    seedTeachingAssignments(db);
    const reader = createCatalogReader(
      () => {
        throw new Error("Instructor details must not use the public catalog");
      },
      (sql, bind) => Promise.resolve(db.prepare(sql).all(...bind)),
    ).getInstructor;
    const result = await reader({ id: "ada" });
    assert.equal(result?.department, "");
    assert.equal(result?.courses.length, 1);
    assert.deepEqual(
      result?.courses[0].offerings.map((item) => item.term),
      ["F26", "S26"],
    );
    assert.deepEqual(
      result?.courses[0].offerings[0].sections.map((section) => section.id),
      ["A"],
    );
    assert.equal(result?.courses[0].offerings[0].sections[0].meetings[0].location, "GHC 1");
    assert.equal(await reader({ id: "ada' OR 1=1--" }), null);
  } finally {
    db.close();
  }
});

void test("an aborted instructor read does not query the catalog", async () => {
  const controller = new AbortController();
  controller.abort();
  const reader = createInstructorReader(() => {
    throw new Error("Unexpected query");
  });
  await assert.rejects(reader({ id: "ada", signal: controller.signal }), {
    name: "AbortError",
  });
});

void test("instructor FCE records load from their own indexed table, including historical courses absent from the catalog", async () => {
  const db = new DatabaseSync(":memory:");
  try {
    db.exec(
      `CREATE TABLE catalog_instructors(id TEXT, name TEXT, department TEXT, payload_json TEXT);
      CREATE TABLE catalog_courses(code TEXT, name TEXT, department TEXT, overall_course REAL, term_id TEXT, payload_json TEXT);
      CREATE TABLE catalog_instructor_fces(instructor_id TEXT, payload_json TEXT);`,
    );
    db.prepare("INSERT INTO catalog_instructors VALUES(?,?,?,?)").run(
      "one",
      "Example",
      "",
      JSON.stringify({ courses: ["99-999"], fce_history_version: 1 }),
    );
    db.prepare("INSERT INTO catalog_instructor_fces VALUES(?,?)").run(
      "one",
      JSON.stringify({
        course_code: "99-999",
        course_name: "Historical course",
        term_id: "F10",
        observations: 1,
        n_responses: 4,
        overall_teaching: 4.5,
        weights: { overall_teaching: 4 },
      }),
    );
    const reader = createInstructorReader((sql, bind) =>
      Promise.resolve(db.prepare(sql).all(...bind)),
    );
    const result = await reader({ id: "one" });
    assert.equal(result?.fceHistoryAvailable, true);
    assert.equal(result?.fceHistory?.[0].metrics.overall_teaching, 4.5);
    assert.equal(result?.courses[0].name, "Historical course");
    assert.equal(result?.courses[0].inCatalog, false);
  } finally {
    db.close();
  }
});
