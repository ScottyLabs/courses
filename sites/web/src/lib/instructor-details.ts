import { type CourseOffering, decodeCourseOffering } from "./course-offerings.ts";
import { decodeInstructorFce, type InstructorFce } from "./instructor-fce.ts";

type Query = (sql: string, bind: (string | number)[]) => Promise<unknown[]>;
export type InstructorDetails = {
  id: string;
  name: string;
  department: string;
  fceHistory?: InstructorFce[];
  fceHistoryAvailable?: boolean;
  courses: {
    code: string;
    name: string;
    department: string;
    overallCourse: number | null;
    inCatalog?: boolean;
    offerings: CourseOffering[];
  }[];
};
type InstructorCourse = InstructorDetails["courses"][number];
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function record(value: unknown): Record<string, unknown> {
  if (!isRecord(value)) throw new TypeError("Invalid instructor catalog record");
  return value;
}
function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}
const order = (term: string) => Number(term.slice(1)) * 3 + ({ S: 0, M: 1, F: 2 }[term[0]] ?? 0);

function courseHistory(courses: unknown[], name: string, history: InstructorFce[]) {
  const byCode = new Map<string, InstructorCourse>();
  for (const value of courses) {
    const row = record(value);
    const code = text(row.code);
    let course = byCode.get(code);
    if (!course) {
      course = {
        code,
        name: text(row.name),
        department: text(row.department),
        overallCourse: typeof row.overallCourse === "number" ? row.overallCourse : null,
        offerings: [],
        inCatalog: true,
      };
      byCode.set(code, course);
    }
    const term = text(row.term);
    if (term) {
      const offering = decodeCourseOffering(JSON.parse(text(row.payload)), term, true);
      offering.sections = offering.sections.filter((section) => section.instructors.includes(name));
      if (offering.sections.length > 0) course.offerings.push(offering);
    }
  }
  for (const row of history) {
    if (!byCode.has(row.code)) {
      byCode.set(row.code, {
        code: row.code,
        name: row.name,
        department: row.department,
        overallCourse: null,
        inCatalog: row.inCatalog,
        offerings: [],
      });
    }
  }
  for (const course of byCode.values()) {
    course.offerings = course.offerings.toSorted((a, b) => order(b.term) - order(a.term));
  }
  return [...byCode.values()];
}

async function readInstructor(
  query: Query,
  id: string,
  signal?: AbortSignal,
): Promise<InstructorDetails | null> {
  signal?.throwIfAborted();
  const rows = await query(
    "SELECT id, name, coalesce(department, '') AS department, payload_json AS payloadJson FROM catalog_instructors WHERE id = ?",
    [id],
  );
  signal?.throwIfAborted();
  if (rows.length === 0) return null;
  const header = record(rows[0]);
  const payload = record(JSON.parse(text(header.payloadJson)));
  const fceHistoryAvailable = payload.fce_history_version === 1;
  const fceRows = fceHistoryAvailable
    ? await query(
        "SELECT payload_json AS payload FROM catalog_instructor_fces WHERE instructor_id = ?",
        [id],
      )
    : [];
  signal?.throwIfAborted();
  const fceHistory = fceRows.map((value) =>
    decodeInstructorFce(JSON.parse(text(record(value).payload))),
  );
  const courses = await query(
    `
    SELECT c.code, c.name, c.department, c.overall_course AS overallCourse,
           c.term_id AS term, c.payload_json AS payload
      FROM catalog_courses c
     WHERE c.code IN (
       SELECT value FROM json_each((SELECT payload_json FROM catalog_instructors WHERE id = ?), '$.courses')
     )
     ORDER BY c.code, c.term_id`,
    [id],
  );
  signal?.throwIfAborted();
  return {
    id: text(header.id),
    name: text(header.name),
    department: text(header.department),
    fceHistoryAvailable,
    fceHistory,
    courses: courseHistory(courses, text(header.name), fceHistory),
  };
}

/** Instructor identities and teaching assignments come only from the member catalog. */
export function createInstructorReader(query: Query) {
  return ({ id, signal }: { id: string; signal?: AbortSignal }) =>
    readInstructor(query, id, signal);
}
