import { decodeCourseDetails } from "./course-details.ts";
import { genedLabel } from "./gened-labels.ts";
import type { CourseSummary } from "./search.ts";
export type CoursePage = {
  course: CourseSummary;
  antirequisites: string[];
  geneds: string[];
  syllabi: { url: string; label: string }[];
};
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function strings(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === "string")
    : [];
}
function syllabus(value: unknown): { url: string; label: string }[] {
  if (!isRecord(value) || typeof value.url !== "string" || !/^https?:\/\//u.test(value.url))
    return [];
  return [
    {
      url: value.url,
      label:
        [value.term_id, value.section]
          .filter((part): part is string => typeof part === "string" && part !== "")
          .join(" ") || "View syllabus",
    },
  ];
}
function gened(value: unknown): string[] {
  if (
    !isRecord(value) ||
    typeof value.id !== "string" ||
    typeof value.college !== "string" ||
    typeof value.curriculum !== "string" ||
    typeof value.category !== "string"
  )
    return [];
  return [
    genedLabel({
      id: value.id,
      college: value.college,
      curriculum: value.curriculum,
      category: value.category,
      name: typeof value.name === "string" ? value.name : "",
      eligibilityTerm: typeof value.eligibility_term === "string" ? value.eligibility_term : "",
    }),
  ];
}
export async function loadCoursePage(
  code: string,
  member: boolean,
  signal: AbortSignal,
): Promise<CoursePage | null> {
  const response = await fetch(`/api/courses/${encodeURIComponent(code)}`, {
    credentials: member ? "same-origin" : "omit",
    cache: "no-store",
    signal,
  });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error("Course details could not be loaded. Please retry.");
  const payload: unknown = await response.json();
  signal.throwIfAborted();
  if (!isRecord(payload)) throw new TypeError("Invalid course details");
  const details = decodeCourseDetails(payload, member);
  return {
    course: { ...details, id: details.code },
    antirequisites: strings(payload.antirequisites),
    geneds: Array.isArray(payload.geneds)
      ? payload.geneds.flatMap((value: unknown) => gened(value))
      : [],
    syllabi: Array.isArray(payload.syllabi)
      ? payload.syllabi.flatMap((item: unknown) => syllabus(item))
      : [],
  };
}
