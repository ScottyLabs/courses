import { personal } from "./profile.ts";
import type { Friend } from "./profile.ts";

export type FriendMatch = {
  andrew_id: string;
  name: string;
  status: Friend["status"] | null;
};
function isMatch(value: unknown): value is FriendMatch {
  return (
    typeof value === "object" &&
    value !== null &&
    "andrew_id" in value &&
    typeof value.andrew_id === "string" &&
    "name" in value &&
    typeof value.name === "string" &&
    "status" in value &&
    (value.status === null ||
      value.status === "accepted" ||
      value.status === "incoming" ||
      value.status === "outgoing")
  );
}

export async function searchFriends(query: string, signal: AbortSignal): Promise<FriendMatch[]> {
  const params = new URLSearchParams({ q: query.trim() });
  const payload = await personal<unknown>(`/api/profile/friends/search?${params}`, { signal });
  if (!Array.isArray(payload) || !payload.every((item) => isMatch(item))) {
    throw new TypeError("Friend search results could not be read.");
  }
  return payload;
}
