import assert from "node:assert/strict";
import { test } from "node:test";
import { aggregateInstructorFces, decodeInstructorFce } from "../src/lib/instructor-fce.ts";
import { instructorHistory } from "../src/lib/instructor-history.ts";

const first = decodeInstructorFce({
  course_code: "15-100",
  course_name: "Computing",
  term_id: "F26",
  observations: 2,
  n_responses: 4,
  total_students: 10,
  overall_teaching: 4,
  clarity: 2,
  weights: { overall_teaching: 4, clarity: 1 },
});
const old = decodeInstructorFce({
  course_code: "15-100",
  term_id: "F10",
  observations: 1,
  n_responses: 6,
  total_students: 30,
  overall_teaching: 2,
  clarity: 5,
  weights: { overall_teaching: 6, clarity: 6 },
});
void test("instructor summaries combine per-metric weights and response rates from counts", () => {
  const aggregate = aggregateInstructorFces([first, old]);
  assert.equal(aggregate.metrics.overall_teaching, 2.8);
  assert.equal(aggregate.metrics.clarity, 32 / 7);
  assert.equal(aggregate.metrics.response_rate, 25);
  assert.equal(aggregate.metrics.hrs_per_week, null);
  assert.equal(aggregate.responses, 10);
  assert.equal(aggregate.observations, 3);
  assert.equal(
    aggregateInstructorFces([first, { ...old, students: null }]).metrics.response_rate,
    null,
  );
  assert.equal(aggregateInstructorFces([]).responses, null);
});
void test("all instructor FCE history is independent of the recent offering snapshot", () => {
  const instructor = {
    id: "1",
    name: "Example",
    department: "",
    courses: [],
    fceHistory: [first, old],
  };
  const rows = instructorHistory(instructor, {
    semesters: "all",
    seasons: "F",
    courses: [],
  });
  assert.deepEqual(
    rows.map((row) => row.term),
    ["F26", "F10"],
  );
  assert.equal(rows[1].metrics?.overall_teaching, 2);
  assert.throws(() => decodeInstructorFce({ course_code: "15-100", term_id: "bad" }), TypeError);
});
