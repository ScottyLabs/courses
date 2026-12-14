import assert from "node:assert/strict";
import { test } from "node:test";
import { matchCourseChoices } from "../src/lib/course-choices.ts";
const courses = [
  {
    code: "15-122",
    name: "Principles of Imperative Computation",
    department: "Computer Science",
  },
  {
    code: "15-112",
    name: "Fundamentals of Programming and Computer Science",
    department: "Computer Science",
  },
  {
    code: "21-127",
    name: "Concepts of Mathematics",
    department: "Mathematical Sciences",
  },
];
void test("course lookup accepts missing dashes, partial codes, names, and minor typos", () => {
  for (const query of [
    "15-122",
    "15122",
    "15 122",
    "15-12",
    "imperative",
    "principles comp",
    "imperatve computation",
  ]) {
    assert.equal(matchCourseChoices(courses, query)[0]?.code, "15-122", query);
  }
  assert.deepEqual(
    matchCourseChoices(courses, "15").map((c) => c.code),
    ["15-112", "15-122"],
  );
  assert.equal(matchCourseChoices(courses, "mathematic")[0]?.code, "21-127");
  assert.deepEqual(matchCourseChoices(courses, ""), []);
  assert.deepEqual(matchCourseChoices(courses, "unrelated"), []);
  assert.deepEqual(matchCourseChoices(courses, "---"), []);
  assert.equal(matchCourseChoices(courses, "15", 1).length, 1);
});
