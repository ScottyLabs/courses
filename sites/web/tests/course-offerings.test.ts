import assert from "node:assert/strict";
import { test } from "node:test";
import { createCatalogReader } from "../src/lib/catalog-reader.ts";
import {
  decodeCourseOffering,
  fetchCourseOffering,
  newestTerms,
  offeringInstructors,
} from "../src/lib/course-offerings.ts";

const course = {
  code: "15-251",
  name: "Theory",
  sections: [
    {
      id: "section-a",
      label: "A",
      kind: "Lecture",
      instructors: ["Member-only name"],
      meetings: [
        { days: ["M", "W"], starts_at: "10:00", ends_at: "11:20", location: "Private room" },
      ],
    },
  ],
};

void test("public section reads retain all meeting times and strip restricted fields", () => {
  const publicOffering = decodeCourseOffering(course, "F26", false);
  assert.equal(publicOffering.term, "F26");
  assert.deepEqual(publicOffering.sections[0].instructors, []);
  assert.deepEqual(publicOffering.sections[0].meetings, [
    {
      days: ["M", "W"],
      startsAt: "10:00",
      endsAt: "11:20",
      location: "",
    },
  ]);
  const member = decodeCourseOffering(course, "F26", true);
  assert.deepEqual(member.sections[0].instructors, ["Member-only name"]);
  assert.equal(member.sections[0].meetings[0].location, "Private room");
});

void test("local offering reads bind the exact term and distinguish missing snapshot rows", async () => {
  const calls: { sql: string; bind: (string | number)[] }[] = [];
  const query = (sql: string, bind: (string | number)[]) => {
    calls.push({ sql, bind });
    return Promise.resolve(bind[1] === "F26" ? [{ payload_json: JSON.stringify(course) }] : []);
  };
  const reader = createCatalogReader(query, () => {
    throw new Error("Public reads must not open member data");
  });
  const offering = await reader.getCourseOffering({ code: "15-251", term: "F26" });
  assert.equal(offering?.sections[0].label, "A");
  assert.deepEqual(offering?.sections[0].instructors, []);
  assert.deepEqual(calls[0].bind, ["15-251", "F26"]);
  assert.equal(await reader.getCourseOffering({ code: "15-251", term: "F20" }), null);
});

void test("past offering requests include their term and discard cancelled responses", async () => {
  const original = globalThis.fetch;
  const controller = new AbortController();
  globalThis.fetch = (input, init) => {
    assert.equal(input, "/api/courses/15-251?term=F20");
    assert.equal(init?.credentials, "omit");
    controller.abort();
    return Promise.resolve(Response.json(course));
  };
  try {
    await assert.rejects(fetchCourseOffering("15-251", "F20", false, controller.signal), {
      name: "AbortError",
    });
  } finally {
    globalThis.fetch = original;
  }
});

void test("offering terms default to the newest available year and semester without duplicates", () => {
  assert.deepEqual(newestTerms(["S26", "F25", "M26", "F26", "F26", "S27"]), [
    "S27",
    "F26",
    "M26",
    "S26",
    "F25",
  ]);
});

void test("selected offering instructors are deduplicated across sections and retain their semester attribution", () => {
  const fall = {
    term: "F26",
    sections: [instructorSection(["Ada", "Grace"]), instructorSection(["Ada", ""])],
  };
  const spring = { term: "S26", sections: [instructorSection(["Grace"])] };
  assert.deepEqual(offeringInstructors([fall, spring]), [
    { name: "Ada", terms: ["F26"] },
    { name: "Grace", terms: ["F26", "S26"] },
  ]);
  assert.deepEqual(offeringInstructors([spring]), [{ name: "Grace", terms: ["S26"] }]);
  assert.deepEqual(offeringInstructors([]), []);
});

function instructorSection(instructors: string[]) {
  return {
    id: "A",
    label: "A",
    kind: "Lecture",
    instructors,
    meetings: [],
  };
}
