import assert from "node:assert/strict";
import { test } from "node:test";
import { parseRequirements } from "../src/lib/course-requirements.ts";
import type { Requirement } from "../src/lib/course-requirements.ts";

const leaf = (code: string, grade = "") => ({
  rule: {
    conditions: [
      { kind: "course", course: { code } },
      ...(grade ? [{ kind: "min_grade", grade, rule_text: `Minimum grade of ${grade}` }] : []),
    ],
  },
  children: [],
});
const group = (operator: string, children: unknown[], required_count = 1) => ({
  rule: { conditions: [], operator, required_count },
  children,
});

void test("the Figma prerequisite groups retain AND/OR structure and grade metadata", () => {
  const node = parseRequirements(
    group("all", [
      group("any", [leaf("15-122", "C"), leaf("15-150", "C")]),
      group("any", [leaf("21-127", "C"), leaf("21-128", "C"), leaf("15-151", "C")]),
    ]),
    "fallback",
  );
  assert.equal(node?.kind, "group");
  if (node?.kind !== "group") throw new Error("Expected the outer AND group");
  assert.equal(node.operator, "all");
  assert.equal(node.children.length, 2);
  assert.deepEqual(node.children[0], {
    kind: "group",
    operator: "any",
    count: 1,
    children: [
      { kind: "course", code: "15-122", grade: "C" },
      { kind: "course", code: "15-150", grade: "C" },
    ],
  });
});

void test("unknown academic conditions remain visible without evaluating fulfillment", () => {
  assert.deepEqual(
    parseRequirements(
      {
        rule: { conditions: [{ kind: "permission", rule_text: "Instructor permission" }] },
        children: [],
      },
      "",
    ),
    { kind: "text", text: "Instructor permission" },
  );
});

void test("at-least-N groups keep the original threshold for display", () => {
  const node = parseRequirements(
    group("any", [leaf("15-122"), leaf("21-127"), leaf("15-150")], 2),
    "",
  );
  assert.equal(node?.kind, "group");
  if (node?.kind !== "group") throw new Error("Expected a threshold group");
  assert.equal(node.count, 2);
  assert.equal(node.children.length, 3);
});

void test("legacy requirement expressions remain verbatim instead of guessing their logic", () => {
  assert.deepEqual(parseRequirements(null, "(15-122 or 15-150) and permission"), {
    kind: "text",
    text: "(15-122 or 15-150) and permission",
  } satisfies Requirement);
  assert.equal(parseRequirements(null, "None"), null);
});
