import { refreshSession } from "./session.ts";
import { decodeCourseDetails } from "./course-details.ts";
import type { CourseSummary } from "./search.ts";

export class PersonalApiError extends Error {
  constructor(
    message: string,
    public status: number,
  ) {
    super(message);
  }
}

export type ProfileCourse = CourseSummary & {
  term_id: string;
  catalogUnavailable?: boolean;
};
export type Friend = {
  id: string;
  name: string;
  status: "accepted" | "incoming" | "outgoing";
  shared_courses: string[];
  schedule_hidden?: boolean;
};
export type Term = { id: string; label: string };

/** Personal API responses must never enter the public catalog cache. */
export async function personal<T>(path: string, init: RequestInit = {}): Promise<T> {
  const response = await fetch(path, {
    ...init,
    credentials: "same-origin",
    cache: "no-store",
  });
  if (!response.ok) {
    if (response.status === 401) {
      void refreshSession();
      throw new Error("Your session expired. Sign in with CMU to continue.");
    }
    const issue: unknown = await response.json().catch(() => null);
    throw new PersonalApiError(
      typeof issue === "object" &&
        issue !== null &&
        "message" in issue &&
        typeof issue.message === "string"
        ? issue.message
        : "The request failed. Please retry.",
      response.status,
    );
  }
  const payload: unknown = response.status === 204 ? undefined : await response.json();
  // eslint-disable-next-line typescript/no-unsafe-type-assertion -- Callers select the documented endpoint response type; course payloads are decoded separately.
  return payload as T;
}
export function jsonBody(method: string, value: unknown): RequestInit {
  return {
    method,
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(value),
  };
}
export function profileCourse(value: unknown, member: boolean): ProfileCourse {
  const course = decodeCourseDetails(value, member);
  const term =
    typeof value === "object" &&
    value !== null &&
    "term_id" in value &&
    typeof value.term_id === "string"
      ? value.term_id
      : "";
  const catalogUnavailable =
    typeof value === "object" &&
    value !== null &&
    "catalog_unavailable" in value &&
    value.catalog_unavailable === true;
  return {
    ...course,
    catalogUnavailable,
    id: `${course.code}-${term}`,
    term_id: term,
  };
}
