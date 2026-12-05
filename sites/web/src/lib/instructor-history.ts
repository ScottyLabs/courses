import type { InstructorDetails } from "./instructor-details.ts";
import type { InstructorFce } from "./instructor-fce.ts";

export type InstructorHistoryFilters = {
  semesters: string;
  seasons: string;
  courses: string[];
};
export type InstructorHistoryRow = {
  term: string;
  code: string;
  name: string;
  inCatalog?: boolean;
} & Partial<Omit<InstructorFce, "term" | "code" | "name" | "inCatalog">>;

const order = (term: string) => Number(term.slice(1)) * 3 + ({ S: 0, M: 1, F: 2 }[term[0]] ?? 0);

export function instructorHistory(
  instructor: InstructorDetails,
  filters: InstructorHistoryFilters,
): InstructorHistoryRow[] {
  const available: InstructorHistoryRow[] =
    (instructor.fceHistory?.length ?? 0) > 0
      ? (instructor.fceHistory ?? [])
      : instructor.courses.flatMap((course) =>
          course.offerings.map((offering) => ({
            term: offering.term,
            code: course.code,
            name: course.name,
            inCatalog: course.inCatalog,
          })),
        );
  const rows = available
    .filter(
      (row) =>
        (filters.courses.length === 0 || filters.courses.includes(row.code)) &&
        filters.seasons.includes(row.term[0]),
    )
    .toSorted((a, b) => order(b.term) - order(a.term) || a.code.localeCompare(b.code));
  const terms = [...new Set(rows.map((row) => row.term))];
  const limit = ["2", "4", "6"].includes(filters.semesters)
    ? Number(filters.semesters)
    : terms.length;
  const selected = new Set(terms.slice(0, limit));
  return rows.filter((row) => selected.has(row.term));
}
