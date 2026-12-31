import { evaluate, type AuditNode } from "../src/lib/program-audit.ts";
import assert from "node:assert/strict";
import { test } from "node:test";
import {
  academicYear,
  copyPlan,
  emptyPlan,
  checkGoal,
  checkGoals,
  type DegreePlan,
  type Entry,
  placeCourses,
  planTerms,
  shortTerm,
  totalUnits,
  uniqueEntries,
  warnings,
} from "../src/lib/degree-plan.ts";

const plan: DegreePlan = emptyPlan(2026);

void test("copying a plan separates courses, Stellic audits and custom requirements", () => {
  const original = {
    ...emptyPlan(2025),
    id: "original",
    revision: 8,
    units: 360,
    programs: ["123:456"],
    courses: [{ code: "15-112", term: "F25" }],
    goals: [{ label: "Math", codes: ["21-120"], count: 1 }],
  };
  const copy = copyPlan(original, "Alternative");
  assert.deepEqual(copy, { ...original, id: "", name: "Alternative", revision: 0 });
  copy.courses[0].term = "S26";
  copy.goals[0].codes.push("21-122");
  copy.programs.pop();
  assert.equal(original.courses[0].term, "F25");
  assert.deepEqual(original.goals[0].codes, ["21-120"]);
  assert.deepEqual(original.programs, ["123:456"]);
});

const taken: Entry = {
  code: "15-112",
  units: 12,
  term: "F26",
  status: "taken",
};
const future: Entry = {
  code: "15-122",
  units: 12,
  term: "S27",
  status: "planned",
};
const choice = (code: string): AuditNode => ({
  screen_name: code,
  constraints: [{ type: "course", data: { course: { code } } }],
});

void test("shared electives need review until there are distinct choices", () => {
  const goals = [
    { label: "Core", codes: [taken.code], count: 1 },
    { label: "Elective", codes: [taken.code, future.code], count: 1 },
  ];
  assert.deepEqual(
    checkGoals(goals, [taken]).map((goal) => goal.status),
    ["Review", "Review"],
  );
  assert.equal(checkGoals(goals, [taken, future])[1].status, "Covered");
});

void test("academic years include unpublished spring and summer terms", () => {
  const terms = planTerms(2026);
  assert.equal(terms.length, 12);
  assert.deepEqual(terms.slice(-3), ["F29", "S30", "M30"]);
  assert.equal(academicYear("S2027"), 2026);
  assert.equal(shortTerm("F2026"), "F26");
  assert.equal(planTerms(2000)[0], "F00");
});

void test("schedule imports skip duplicates and give profile history credit once", () => {
  const courses = placeCourses(plan, [taken], ["15-112", "15-122", "15-122"], "S27");
  assert.deepEqual(courses, [{ code: "15-122", term: "S27" }]);
  assert.deepEqual(placeCourses({ ...plan, courses }, [], ["15-122"], "F27"), courses);
  const entries = uniqueEntries([
    { ...taken, status: "taking" },
    future,
    taken,
    { ...future, term: "F27" },
  ]);
  assert.deepEqual(entries, [taken, future]);
  assert.equal(totalUnits(entries), 24);
  const goal = { label: "Core", count: 2, codes: ["15-112", "15-122"] };
  assert.equal(checkGoal(goal, [taken]).status, "Open");
  assert.equal(checkGoal(goal, entries).status, "Covered");
});

void test("nested program choices combine minimum units and course counts without double credit", () => {
  const group: AuditNode = {
    choices: [choice("15-112"), choice("15-122"), choice("15-150")],
    constraints: [
      { type: "anyxof", data: { is_and: false, x: 2 } },
      { type: "minxunits", data: { units: 24 } },
    ],
  };
  assert.equal(evaluate(group, [taken]).status, "Open");
  assert.equal(evaluate(group, [taken, { ...future, units: 6 }]).status, "Open");
  assert.equal(evaluate(group, [taken, future]).status, "Covered");
  assert.equal(
    evaluate({ choices: [choice("15-112"), choice("15-112")] }, [taken]).status,
    "Review",
  );
  assert.equal(
    evaluate({ constraints: [{ type: "mingrade", data: {} }] }, [taken]).status,
    "Review",
  );
});

void test("explicit course sets support units and complex eligibility stays visible", () => {
  const options = { courses: ["15-112", "15-122"] };
  const data = { x: 24, is_units: true, conditional_course_sets: [options] };
  const node = { constraints: [{ type: "xfromcourseset", data }] };
  assert.equal(evaluate(node, [taken]).status, "Open");
  assert.equal(evaluate(node, [taken, future]).status, "Covered");
  Object.assign(options, { code_patterns: ["15-***"] });
  assert.equal(evaluate(node, [taken, future]).status, "Review");
});

void test("prerequisite checks require earlier terms and recognize alternate pathways", () => {
  const course = {
    code: "15-122",
    name: "Test",
    units: 12,
    prerequisites: "15-112",
    tree: null,
    offered: ["S27"],
  };
  assert.deepEqual(warnings(course, "S27", [taken]), []);
  assert.equal(warnings(course, "S27", [{ ...taken, term: "S27" }]).length, 1);
  assert.equal(warnings(course, "S29", [taken]).length, 1);
  assert.equal(warnings(course, "F28", [taken]).length, 1);
});

void test("empty optional branches cannot satisfy a degree choice without coursework", () => {
  const group: AuditNode = {
    choices: [{ choices: [choice("15-112")], constraints: [{ type: "anyxof", data: { x: 0 } }] }],
    constraints: [{ type: "anyxof", data: { x: 1 } }],
  };
  assert.equal(evaluate(group, []).status, "Review");
});

void test("specialized major credit limits stay visible for manual review", () => {
  const node: AuditNode = {
    choices: [choice("15-112")],
    constraints: [
      { type: "anyxof", data: { x: 1, is_and: true } },
      {
        type: "minxunits",
        data: { units: 9, is_each: true },
        type_string: "At least 9 units per course",
      },
    ],
  };
  assert.equal(evaluate(node, [taken]).status, "Review");
});
