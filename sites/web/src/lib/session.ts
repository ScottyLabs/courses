import { derived, get, writable } from "svelte/store";

type Session =
  | { status: "loading" | "signed-out" | "unavailable" }
  | {
      status: "signed-in";
      name: string;
      canAccessMemberCatalog: boolean;
      memberAccessMessage?: string;
    };

const state = writable<Session>({ status: "loading" });
export const session = { subscribe: state.subscribe };
export const loggedIn = derived(session, ($session) => $session.status === "signed-in");
export const canAccessMemberData = derived(
  session,
  ($session) => $session.status === "signed-in" && $session.canAccessMemberCatalog,
);

let pending: Promise<void> | undefined;

export function refreshSession(): Promise<void> {
  pending ??= readSession()
    .then((next) => {
      const previous = get(state);
      // Focus/visibility checks must not reload the member catalog when access is unchanged.
      if (JSON.stringify(previous) !== JSON.stringify(next)) state.set(next);
    })
    .finally(() => {
      pending = undefined;
    });
  return pending;
}

async function readSession(): Promise<Session> {
  try {
    const response = await fetch("/auth/status", {
      credentials: "same-origin",
      cache: "no-store",
    });
    if (response.ok) {
      const payload: unknown = await response.json();
      if (typeof payload === "object" && payload !== null && "name" in payload) {
        if (payload.name === null) return { status: "signed-out" };
        if (typeof payload.name === "string") {
          const canAccessMemberCatalog =
            "can_access_member_catalog" in payload && payload.can_access_member_catalog === true;
          const memberAccessMessage = canAccessMemberCatalog
            ? undefined
            : await readMemberAccessMessage();
          return {
            status: "signed-in",
            name: payload.name,
            canAccessMemberCatalog,
            ...(memberAccessMessage === undefined ? {} : { memberAccessMessage }),
          };
        }
      }
    }
  } catch {
    // The UI can retry if the session endpoint is unavailable.
  }
  return { status: "unavailable" };
}

async function readMemberAccessMessage(): Promise<string | undefined> {
  try {
    const access = await fetch("/api/me", { credentials: "same-origin", cache: "no-store" });
    if (access.ok) return undefined;
    const issue: unknown = await access.json();
    if (
      typeof issue === "object" &&
      issue !== null &&
      "message" in issue &&
      typeof issue.message === "string"
    ) {
      return issue.message;
    }
  } catch {
    // Preserve the recognized session if the access explanation is unavailable.
  }
  return undefined;
}
