import assert from "node:assert/strict";
import { test } from "node:test";
import {
  collegeLabel,
  curriculumLabel,
  categoryLabel,
  compareCurricula,
} from "../src/lib/gened-labels.ts";

void test("entry-year labels preserve cohort ranges and open-ended eligibility", () => {
  assert.equal(
    curriculumLabel("Dietrich College - General Education - EY2024+"),
    "Entered in 2024 or later",
  );
  assert.equal(
    curriculumLabel("Dietrich College - General Education - EY2021-2023"),
    "Entered in 2021-2023",
  );
  assert.equal(
    curriculumLabel("EY2025 BHA - General Education Requirements"),
    "Humanities and Arts / Entered in 2025",
  );
  assert.equal(curriculumLabel("MCS General Education Requirements (2001)"), "2001 curriculum");
  assert.ok(compareCurricula("EY2021-2023", "EY2024+") > 0);
});

void test("college and major abbreviations expand without changing course identifiers", () => {
  assert.equal(collegeLabel("CIT"), "College of Engineering");
  assert.notEqual(
    curriculumLabel("EY2018 Pittsburgh - SHS General Education Requirements"),
    curriculumLabel("EY2018 Pittsburgh - DC General Education Requirements"),
  );
  assert.equal(
    categoryLabel("General Education / Science and Engineering (CS and AI)"),
    "Science and Engineering (Computer Science and Artificial Intelligence)",
  );
  assert.equal(categoryLabel("15-112"), "15-112");
});
