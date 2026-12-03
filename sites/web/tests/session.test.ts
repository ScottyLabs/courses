import assert from "node:assert/strict";
import { test } from "node:test";
import { get } from "svelte/store";
import { session, loggedIn, canAccessMemberData, refreshSession } from "../src/lib/session.ts";

void test("refresh updates login and member access without re-emitting unchanged sessions", async () => {
  const originalFetch = globalThis.fetch;
  let payload: { name: string | null; can_access_member_catalog: boolean } = {
    name: null,
    can_access_member_catalog: false,
  };
  let emissions = 0;
  const unsubscribe = session.subscribe(() => {
    emissions++;
  });
  globalThis.fetch = (input) =>
    Promise.resolve(
      input === "/api/me"
        ? Response.json({ message: "Your session has expired. Sign in again." }, { status: 403 })
        : Response.json(payload),
    );
  try {
    await refreshSession();
    assert.equal(get(loggedIn), false);
    payload = { name: "Test Member", can_access_member_catalog: true };
    await refreshSession();
    assert.equal(get(loggedIn), true);
    assert.equal(get(canAccessMemberData), true);
    const before = emissions;
    await refreshSession();
    assert.equal(emissions, before);
    payload = { name: "Test Member", can_access_member_catalog: false };
    await refreshSession();
    assert.equal(get(loggedIn), true);
    assert.equal(get(canAccessMemberData), false);
    const restricted = get(session);
    assert.equal(
      restricted.status === "signed-in" ? restricted.memberAccessMessage : undefined,
      "Your session has expired. Sign in again.",
    );
    payload = { name: null, can_access_member_catalog: false };
    await refreshSession();
    assert.equal(get(loggedIn), false);
    assert.equal(get(canAccessMemberData), false);
  } finally {
    unsubscribe();
    globalThis.fetch = originalFetch;
  }
});
