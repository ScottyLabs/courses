import type { CourseSummary } from "./search.ts";

type Details = Omit<CourseSummary, "id">;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function record(value: unknown): Record<string, unknown> {
  return isRecord(value) ? value : {};
}
function strings(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === "string")
    : [];
}
function number(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/** Only authorized responses contribute member-only fields to the UI. */
export function decodeCourseDetails(value: unknown, member: boolean): Details {
  const course = record(value);
  if (typeof course.code !== "string" || typeof course.name !== "string") {
    throw new TypeError("The course details could not be read.");
  }
  const fce = member ? record(course.fce) : {};
  const sections = member && Array.isArray(course.sections) ? course.sections.map(record) : [];
  return {
    code: course.code,
    name: course.name,
    department: typeof course.department === "string" ? course.department : "",
    units: number(course.units) ?? 0,
    description: typeof course.description === "string" ? course.description : "",
    prerequisites: typeof course.prerequisites === "string" ? course.prerequisites : "",
    prerequisiteTree: course.prerequisite_tree ?? null,
    corequisites: strings(course.corequisites),
    offeredTerms: strings(course.offered_terms),
    hoursPerWeek: number(fce.hrs_per_week),
    overallCourse: number(fce.overall_course),
    instructors: member ? strings(course.instructors) : [],
    locations: [
      ...new Set(
        sections.flatMap((section) =>
          strings(section.locations).concat(
            Array.isArray(section.meetings)
              ? section.meetings
                  .map(record)
                  .map((meeting) => meeting.location)
                  .filter((location): location is string => typeof location === "string")
              : [],
          ),
        ),
      ),
    ],
  };
}

export async function loadCourseDetails(
  code: string,
  member: boolean,
  signal: AbortSignal,
): Promise<Details> {
  const response = await fetch(`/api/courses/${encodeURIComponent(code)}`, {
    credentials: member ? "same-origin" : "omit",
    cache: "no-store",
    signal,
  });
  if (!response.ok) {
    if (response.status === 401 || response.status === 403)
      throw new Error(
        "Your CMU access could not be confirmed. Refresh your sign-in status and try again.",
      );
    throw new Error("Course details are unavailable. Please try again.");
  }
  const payload: unknown = await response.json();
  signal.throwIfAborted();
  return decodeCourseDetails(payload, member);
}
