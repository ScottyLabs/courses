import assert from "node:assert/strict";
import { test } from "node:test";
import {
  navigableRequirements,
  programRequirements,
  requirementCohorts,
  requirementGroups,
} from "../src/lib/gened-navigation.ts";
import type { FilterChoices } from "../src/lib/search.ts";
function choice(id: string, curriculum: string, category: string): FilterChoices["geneds"][number] {
  return {
    id,
    curriculum,
    category,
    college: "SCS",
    name: `${curriculum} - ${category}`,
    eligibilityTerm: "S27",
  };
}
void test("program-specific lists include shared requirements without admitting another program", () => {
  const items = navigableRequirements([
    choice("shared", "EY2023+ SCS - General Education", "General Education / Writing"),
    choice("cs", "EY2018 - SCS General Education Requirements (CS)", "Science"),
    choice("ai", "EY2018 - SCS General Education Requirements (AI)", "Science"),
  ]);
  assert.deepEqual(
    programRequirements(items, "SCS", "Computer Science").map((item) => item.id),
    ["shared", "cs"],
  );
  assert.deepEqual(
    programRequirements(items, "SCS", "").map((item) => item.id),
    ["shared"],
  );
});
void test("entry years and catalog years stay distinct and sort newest first", () => {
  const items = navigableRequirements([
    choice("catalog", "SCS General Education Requirements (2017)", "Writing"),
    choice("entry", "EY2018 - SCS General Education Requirements (CS)", "Writing"),
    choice("recent", "EY2023+ SCS - General Education", "Writing"),
  ]);
  assert.deepEqual(
    requirementCohorts(items).map((item) => item.label),
    ["Entered 2023 or later", "Entered 2018", "2017 catalog"],
  );
});
void test("nested requirements have short labels and retain searchable official wording", () => {
  const items = navigableRequirements([
    choice(
      "one",
      "EY2023+ SCS - General Education",
      "General Education / Science / Lab Requirement",
    ),
  ]);
  const groups = requirementGroups(items, "lab");
  assert.equal(groups[0].heading, "Science");
  assert.equal(groups[0].items[0].navigation.requirementLabel, "Lab");
  assert.equal(groups[0].items[0].id, "one");
  assert.equal(requirementGroups(items, "does not exist").length, 0);
});
void test("unknown published curricula remain available without assigning a degree or year", () => {
  const [item] = navigableRequirements([
    choice("unknown", "New unmapped curriculum", "Requirements / Special requirement"),
  ]);
  assert.deepEqual(item.navigation.programs, []);
  assert.equal(item.navigation.cohortLabel, "New unmapped curriculum");
});
void test("matching labels alone never deduplicate distinct approved course sets", () => {
  const items = navigableRequirements([
    choice("one", "EY2023+ SCS - General Education", "Writing"),
    choice("two", "EY2023+ SCS - General Education", "Writing"),
  ]);
  assert.equal(requirementGroups(items, "")[0].items.length, 2);
  items[0].navigation.equivalenceKey = "same-applicability-and-courses";
  items[1].navigation.equivalenceKey = "same-applicability-and-courses";
  assert.equal(requirementGroups(items, "")[0].items.length, 1);
});

void test("SCS subrequirement program restrictions survive college-wide curriculum grouping", () => {
  const items = navigableRequirements([
    choice(
      "bio",
      "EY2023+ SCS - General Education",
      "Science and Engineering / Science and Engineering (CB) / Lab Requirement",
    ),
    choice(
      "cs",
      "EY2023+ SCS - General Education",
      "Science and Engineering / Science and Engineering (CS, AI, HCI, ROB) / Lab Requirement",
    ),
  ]);
  assert.deepEqual(
    programRequirements(items, "SCS", "Computer Science").map((item) => item.id),
    ["cs"],
  );
  assert.deepEqual(
    programRequirements(items, "SCS", "Computational Biology").map((item) => item.id),
    ["bio"],
  );
  assert.ok(items[1].navigation.programs.includes("Robotics"));
});
