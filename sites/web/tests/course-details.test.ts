import assert from "node:assert/strict";
import { test } from "node:test";
import { decodeCourseDetails, loadCourseDetails } from "../src/lib/course-details.ts";

const course = {
  code: "15-251",
  name: "Theory",
  department: "Computer Science",
  units: 12,
  prerequisites: "15-151",
  corequisites: ["21-127"],
  offered_terms: ["F25"],
  fce: { overall_course: 4.3, hrs_per_week: 11.5 },
  instructors: ["Example Instructor"],
  sections: [{ locations: ["Example room"] }],
};

void test("public course details discard member fields even if a response includes them", () => {
  const publicCourse = decodeCourseDetails(course, false);
  assert.equal(publicCourse.prerequisites, "15-151");
  assert.deepEqual(publicCourse.corequisites, ["21-127"]);
  assert.equal(publicCourse.overallCourse, null);
  assert.equal(publicCourse.hoursPerWeek, null);
  assert.deepEqual(publicCourse.instructors, []);
  assert.deepEqual(publicCourse.locations, []);
});

void test("authorized course details expose ratings and instructors and preserve missing values", () => {
  const memberCourse = decodeCourseDetails(course, true);
  assert.equal(memberCourse.overallCourse, 4.3);
  assert.equal(memberCourse.hoursPerWeek, 11.5);
  assert.deepEqual(memberCourse.instructors, ["Example Instructor"]);
  assert.deepEqual(memberCourse.locations, ["Example room"]);
  const missing = decodeCourseDetails({ code: "15-251", name: "Theory" }, true);
  assert.equal(missing.hoursPerWeek, null);
  assert.equal(missing.overallCourse, null);
  assert.deepEqual(missing.instructors, []);
});

void test("a cancelled details response cannot be committed after access changes", async () => {
  const originalFetch = globalThis.fetch;
  const controller = new AbortController();
  globalThis.fetch = () => {
    controller.abort();
    return Promise.resolve(Response.json(course));
  };
  try {
    await assert.rejects(loadCourseDetails("15-251", true, controller.signal), {
      name: "AbortError",
    });
  } finally {
    globalThis.fetch = originalFetch;
  }
});
