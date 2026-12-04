import assert from "node:assert/strict";
import { test } from "node:test";
import { writable } from "svelte/store";
import { waitForCatalogAudience } from "../src/lib/catalog-audience.ts";

void test("catalog selection waits for identity and chooses only the member snapshot", async () => {
  const session = writable({ status: "loading", canAccessMemberCatalog: false });
  let selected: boolean | undefined;
  const pending = waitForCatalogAudience(session).then((member) => {
    selected = member;
  });
  await Promise.resolve();
  assert.equal(selected, undefined);
  session.set({ status: "signed-in", canAccessMemberCatalog: true });
  await pending;
  assert.equal(selected, true);
});

void test("public selection covers signed-out, unavailable and restricted sessions", async () => {
  const selections = await Promise.all(
    ["signed-out", "unavailable", "signed-in"].map((status) =>
      waitForCatalogAudience(writable({ status, canAccessMemberCatalog: false })),
    ),
  );
  assert.deepEqual(selections, [false, false, false]);
});
