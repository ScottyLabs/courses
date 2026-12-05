export type CourseMeeting = {
  days: string[];
  startsAt: string;
  endsAt: string;
  location: string;
};
export type CourseSection = {
  id: string;
  label: string;
  kind: string;
  instructors: string[];
  meetings: CourseMeeting[];
};
export type CourseOffering = { term: string; sections: CourseSection[] };

export type OfferingInstructor = { name: string; terms: string[] };
export function offeringInstructors(offerings: CourseOffering[]): OfferingInstructor[] {
  const instructors = new Map<string, Set<string>>();
  for (const offering of offerings) {
    for (const section of offering.sections) {
      for (const name of section.instructors) {
        if (name.trim() === "") continue;
        const terms = instructors.get(name) ?? new Set<string>();
        terms.add(offering.term);
        instructors.set(name, terms);
      }
    }
  }
  return [...instructors]
    .map(([name, terms]) => ({ name, terms: newestTerms([...terms]) }))
    .toSorted((a, b) => a.name.localeCompare(b.name));
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function record(value: unknown): Record<string, unknown> {
  return isRecord(value) ? value : {};
}
function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}
function strings(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === "string")
    : [];
}

/** Public reads retain meeting times but never instructor identities or rooms. */
export function decodeCourseOffering(
  payload: unknown,
  term: string,
  member: boolean,
): CourseOffering {
  const course = record(payload);
  if (typeof course.code !== "string" || typeof course.name !== "string") {
    throw new TypeError("The course offering could not be read.");
  }
  const sections = Array.isArray(course.sections) ? course.sections : [];
  return {
    term,
    sections: sections.map((sectionValue, index) => {
      const section = record(sectionValue);
      return {
        id: text(section.id) || `${term}-${index}`,
        label: text(section.label) || text(section.id) || "Section not listed",
        kind: text(section.kind),
        instructors: member ? strings(section.instructors) : [],
        meetings: (Array.isArray(section.meetings) ? section.meetings : []).map((meetingValue) => {
          const meeting = record(meetingValue);
          return {
            days: strings(meeting.days),
            startsAt: text(meeting.starts_at),
            endsAt: text(meeting.ends_at),
            location: member ? text(meeting.location) : "",
          };
        }),
      };
    }),
  };
}

/** Full-history HTTP reads cover terms omitted from the smaller browser snapshot. */
export async function fetchCourseOffering(
  code: string,
  term: string,
  member: boolean,
  signal: AbortSignal,
): Promise<CourseOffering> {
  const response = await fetch(
    `/api/courses/${encodeURIComponent(code)}?${new URLSearchParams({ term })}`,
    {
      credentials: member ? "same-origin" : "omit",
      cache: "no-store",
      signal,
    },
  );
  if (!response.ok) {
    if (response.status === 401 || response.status === 403) {
      throw new Error("Refresh your CMU sign-in to view these sections.");
    }
    throw new Error("Sections could not be loaded. Please retry.");
  }
  const payload: unknown = await response.json();
  signal.throwIfAborted();
  return decodeCourseOffering(payload, term, member);
}

export function termLabel(term: string): string {
  const match = /^([FSM])(\d{2}|\d{4})$/u.exec(term);
  if (!match) return term;
  const season = ({ F: "Fall", S: "Spring", M: "Summer" } as Record<string, string>)[match[1]];
  return `${season} ${match[2].length === 2 ? `20${match[2]}` : match[2]}`;
}

function termOrder(term: string): number {
  const match = /^([FSM])(\d{2}|\d{4})$/u.exec(term);
  if (!match) return -1;
  return (
    Number(match[2].length === 2 ? `20${match[2]}` : match[2]) * 3 +
    ({ S: 0, M: 1, F: 2 } as Record<string, number>)[match[1]]
  );
}

export function newestTerms(terms: string[]): string[] {
  return [...new Set(terms)].toSorted(
    (left, right) => termOrder(right) - termOrder(left) || left.localeCompare(right),
  );
}

type Query = (sql: string, bind: (string | number)[]) => Promise<unknown[]>;

export function createCourseOfferingReader(queryPublic: Query, queryMember: Query) {
  return {
    getCourseOffering: async ({
      code,
      term,
      audience = "public",
      signal,
    }: {
      code: string;
      term: string;
      audience?: "public" | "member";
      signal?: AbortSignal;
    }) => {
      signal?.throwIfAborted();
      const member = audience === "member";
      const rows = await (member ? queryMember : queryPublic)(
        "SELECT payload_json FROM catalog_courses WHERE code = ? AND term_id = ?",
        [code, term],
      );
      signal?.throwIfAborted();
      if (rows.length === 0) return null;
      const row = rows[0];
      if (
        typeof row !== "object" ||
        row === null ||
        !("payload_json" in row) ||
        typeof row.payload_json !== "string"
      ) {
        throw new TypeError("The course offering could not be read.");
      }
      return decodeCourseOffering(JSON.parse(row.payload_json), term, member);
    },
  };
}
