import {
  decodeInstructorFce,
  aggregateInstructorFces,
  type InstructorFce,
} from "./instructor-fce.ts";
import { newestTerms } from "./course-offerings.ts";

export type CourseFce = InstructorFce & {
  sourceRow: number;
  instructor: string;
  instructorId: string;
  section: string;
  teachingAssistant: boolean;
};
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
const text = (value: unknown) => (typeof value === "string" ? value : "");
export function decodeCourseFce(value: unknown): CourseFce {
  if (!isRecord(value) || typeof value.source_row !== "number")
    throw new TypeError("Invalid course FCE record");
  const responses = typeof value.n_responses === "number" ? value.n_responses : 0;
  const weights = Object.fromEntries(Object.keys(value).map((key) => [key, responses]));
  return {
    ...decodeInstructorFce({ ...value, weights, observations: 1 }),
    sourceRow: value.source_row,
    instructor: text(value.instructor) || "Instructor not recorded",
    instructorId: text(value.instructor_id),
    section: text(value.section),
    teachingAssistant: value.college === "Teaching Assistants",
  };
}
export async function loadCourseFces(code: string, signal: AbortSignal): Promise<CourseFce[]> {
  const response = await fetch(`/api/courses/${encodeURIComponent(code)}/fces`, {
    credentials: "same-origin",
    cache: "no-store",
    signal,
  });
  if (!response.ok)
    throw new Error(
      response.status === 401 || response.status === 403
        ? "Refresh your CMU sign-in to view course evaluations."
        : "Course evaluations could not be loaded. Please retry.",
    );
  const payload: unknown = await response.json();
  signal.throwIfAborted();
  if (!Array.isArray(payload)) throw new TypeError("Invalid course FCE history");
  return payload.map((value: unknown) => decodeCourseFce(value));
}
export function filterCourseFces(
  rows: CourseFce[],
  semesters: string,
  seasons: string,
  instructor: string,
  includeTas: boolean,
) {
  const available = rows.filter(
    (row) => (includeTas || !row.teachingAssistant) && seasons.includes(row.term[0]),
  );
  const terms = newestTerms(available.map((row) => row.term));
  const selected = new Set(semesters === "all" ? terms : terms.slice(0, Number(semesters)));
  return available
    .filter(
      (row) =>
        selected.has(row.term) &&
        (!instructor || (row.instructorId || row.instructor) === instructor),
    )
    .toSorted(
      (a, b) =>
        terms.indexOf(a.term) - terms.indexOf(b.term) ||
        a.instructor.localeCompare(b.instructor) ||
        a.section.localeCompare(b.section),
    );
}
export function courseInstructorSummaries(rows: CourseFce[]) {
  const groups = new Map<string, CourseFce[]>();
  for (const row of rows) {
    const key = `${row.teachingAssistant ? "ta:" : "faculty:"}${row.instructorId || row.instructor}`;
    const group = groups.get(key) ?? [];
    group.push(row);
    groups.set(key, group);
  }
  return [...groups.values()]
    .map((observations) =>
      Object.assign(
        {
          instructor: observations[0].instructor,
          instructorId: observations[0].instructorId,
          teachingAssistant: observations[0].teachingAssistant,
          semesters: new Set(observations.map((row) => row.term)).size,
        },
        aggregateInstructorFces(observations),
      ),
    )
    .toSorted((a, b) => a.instructor.localeCompare(b.instructor));
}
