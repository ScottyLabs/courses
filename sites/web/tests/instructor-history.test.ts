import assert from "node:assert/strict";
import { test } from "node:test";
import { instructorHistory } from "../src/lib/instructor-history.ts";
import type { InstructorDetails } from "../src/lib/instructor-details.ts";

const instructor: InstructorDetails = {
  id: "1",
  name: "Example",
  department: "",
  courses: [
    {
      code: "15-100",
      name: "Computing",
      department: "",
      overallCourse: 4,
      offerings: ["S27", "F26", "M26", "S26"].map((term) => ({
        term,
        sections: [],
      })),
    },
    {
      code: "15-200",
      name: "Systems",
      department: "",
      overallCourse: 5,
      offerings: ["S27", "F26"].map((term) => ({ term, sections: [] })),
    },
  ],
};
void test("history selects recent matching semesters across courses without attributing course-wide ratings", () => {
  const rows = instructorHistory(instructor, {
    semesters: "2",
    seasons: "FS",
    courses: [],
  });
  assert.deepEqual(
    rows.map((row) => `${row.term}:${row.code}`),
    ["S27:15-100", "S27:15-200", "F26:15-100", "F26:15-200"],
  );
  assert.equal("overallCourse" in rows[0], false);
  assert.deepEqual(
    instructorHistory(instructor, {
      semesters: "all",
      seasons: "M",
      courses: ["15-100"],
    }),
    [{ term: "M26", code: "15-100", name: "Computing", inCatalog: undefined }],
  );
  assert.deepEqual(
    instructorHistory(instructor, {
      semesters: "all",
      seasons: "",
      courses: [],
    }),
    [],
  );
  assert.deepEqual(
    instructorHistory(instructor, {
      semesters: "4",
      seasons: "FSM",
      courses: ["missing"],
    }),
    [],
  );
});
