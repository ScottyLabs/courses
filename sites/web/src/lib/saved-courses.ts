import { refreshSession } from "./session.ts";

const storageKey = "cmucourses-saved";

export function readLocalSaved(): string[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
    return Array.isArray(value)
      ? [
          ...new Set(
            value.filter(
              (code): code is string => typeof code === "string" && /^\d{2}-\d{3}$/u.test(code),
            ),
          ),
        ]
      : [];
  } catch {
    return [];
  }
}
export async function loadSaved(member: boolean, signal: AbortSignal): Promise<string[]> {
  if (!member) return readLocalSaved();
  const response = await fetch("/api/profile/courses", {
    credentials: "same-origin",
    cache: "no-store",
    signal,
  });
  if (response.status === 401) void refreshSession();
  if (!response.ok) {
    throw new Error(
      response.status === 401
        ? "Your session expired. Sign in with CMU to continue."
        : "Saved courses could not be loaded. Please retry.",
    );
  }
  const items: unknown = await response.json();
  if (!Array.isArray(items)) {
    throw new TypeError("Saved courses could not be read.");
  }
  return items.flatMap((item: unknown) =>
    typeof item === "object" && item !== null && "code" in item && typeof item.code === "string"
      ? [item.code]
      : [],
  );
}
export async function setSaved(code: string, save: boolean, member: boolean, signal?: AbortSignal) {
  if (!member) {
    const previous = readLocalSaved();
    localStorage.setItem(
      storageKey,
      JSON.stringify(
        save ? [...new Set([...previous, code])] : previous.filter((item) => item !== code),
      ),
    );
    return;
  }
  const response = await fetch(`/api/profile/courses/${encodeURIComponent(code)}`, {
    method: save ? "PUT" : "DELETE",
    credentials: "same-origin",
    signal,
    ...(save
      ? {
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ status: "saved" }),
        }
      : {}),
  });
  if (response.status === 401) void refreshSession();
  if (!response.ok) {
    throw new Error(
      response.status === 401
        ? "Your session expired. Sign in with CMU to continue."
        : "The course could not be saved. Please retry.",
    );
  }
}

export function removeLocalSaved(code: string) {
  localStorage.setItem(
    storageKey,
    JSON.stringify(readLocalSaved().filter((item) => item !== code)),
  );
}

/** Explicit import is resumable: failed and unattempted codes remain local. */
export async function importLocalSaved(signal?: AbortSignal) {
  for (const code of readLocalSaved()) {
    // eslint-disable-next-line no-await-in-loop -- Clear each successful import before attempting the next, so failures remain resumable.
    await setSaved(code, true, true, signal);
    removeLocalSaved(code);
  }
}
