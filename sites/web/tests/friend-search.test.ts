import assert from "node:assert/strict";
import { test } from "node:test";
import { searchFriends } from "../src/lib/friend-search.ts";

void test("friend lookup binds the query, forwards cancellation, and validates result identities", async () => {
  const originalFetch = globalThis.fetch;
  const controller = new AbortController();
  const matches = [{ andrew_id: "etashj", name: "Etash Jhanji", status: null }];
  let payload: unknown = matches;
  globalThis.fetch = (input, init) => {
    assert.equal(input, "/api/profile/friends/search?q=Etash+Jhanji");
    assert.equal(init?.signal, controller.signal);
    assert.equal(init?.credentials, "same-origin");
    assert.equal(init?.cache, "no-store");
    return Promise.resolve(Response.json(payload));
  };
  try {
    assert.deepEqual(await searchFriends(" Etash Jhanji ", controller.signal), matches);
    payload = [{ andrew_id: "etashj", name: "Etash Jhanji", status: "accepted" }];
    assert.deepEqual(await searchFriends("Etash Jhanji", controller.signal), payload);
    payload = [{ subject: "private-owner", name: "Etash Jhanji" }];
    await assert.rejects(searchFriends("Etash Jhanji", controller.signal), TypeError);
    payload = { message: "invalid response" };
    await assert.rejects(searchFriends("Etash Jhanji", controller.signal), TypeError);
  } finally {
    globalThis.fetch = originalFetch;
  }
});
