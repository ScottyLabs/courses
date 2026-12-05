import assert from "node:assert/strict";
import { test } from "node:test";
import {
  decodeCourseFce,
  filterCourseFces,
  courseInstructorSummaries,
} from "../src/lib/course-fce.ts";

function survey(
  source_row: number,
  instructor: string,
  term_id: string,
  responses: number | null,
  teaching: number | null,
  extra = {},
) {
  return decodeCourseFce({
    source_row,
    instructor,
    instructor_id: instructor,
    term_id,
    course_code: "15-122",
    section: "A",
    n_responses: responses,
    total_students: 10,
    overall_teaching: teaching,
    ...extra,
  });
}
void test("full course history preserves old semesters, instructor identities, sections and every metric", () => {
  const row = survey(2, "Ada", "F10", 4, 4, {
    section: "B",
    clarity: 3,
    respect: 5,
    response_rate: 40,
  });
  assert.equal(row.section, "B");
  assert.equal(row.metrics.clarity, 3);
  assert.equal(row.metrics.respect, 5);
  assert.equal(row.metrics.response_rate, 40);
  assert.equal(filterCourseFces([row], "all", "FSM", "", false).length, 1);
});
void test("instructor aggregates use each metric's available responses and never blend instructors", () => {
  const rows = [
    survey(2, "Ada", "F10", 2, 5, { clarity: null }),
    survey(3, "Ada", "S26", 6, 3, { clarity: 2 }),
    survey(4, "Grace", "S26", 4, 1),
  ];
  const result = courseInstructorSummaries(rows);
  assert.equal(result.length, 2);
  assert.equal(result[0].metrics.overall_teaching, 3.5);
  assert.equal(result[0].metrics.clarity, 2);
  assert.equal(result[0].metrics.response_rate, 40);
  assert.equal(result[1].metrics.overall_teaching, 1);
});
void test("semester windows are course-wide, TA records are opt-in, and empty seasons show nothing", () => {
  const rows = [
    survey(2, "Ada", "F10", 2, 5),
    survey(3, "Grace", "S26", 4, 1),
    survey(4, "Grace", "F25", 4, 2),
    survey(5, "TA", "S26", 2, 5, { college: "Teaching Assistants" }),
  ];
  assert.equal(filterCourseFces(rows, "all", "FSM", "", false).length, 3);
  assert.equal(filterCourseFces(rows, "all", "FSM", "", true).length, 4);
  assert.equal(filterCourseFces(rows, "2", "FSM", "Ada", false).length, 0);
  assert.equal(filterCourseFces(rows, "all", "", "", false).length, 0);
});
void test("missing responses and scores stay unavailable rather than becoming zero", () => {
  const result = courseInstructorSummaries([survey(2, "Ada", "S26", null, null)])[0];
  assert.equal(result.responses, null);
  assert.equal(result.metrics.overall_teaching, null);
  assert.equal(result.metrics.response_rate, null);
  assert.throws(() => decodeCourseFce({ source_row: 1, course_code: "15-122", term_id: "bogus" }));
});
