import assert from "node:assert/strict";
import { test } from "node:test";
import { importLocalSaved, loadSaved, readLocalSaved, setSaved } from "../src/lib/saved-courses.ts";

void test("anonymous saves stay local and explicit account import resumes after a partial failure", async () => {
  const originalFetch = globalThis.fetch;
  const { data, restore } = mockStorage();
  const requests: string[] = [];
  let fail = true;
  globalThis.fetch = (input, init) => {
    const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
    requests.push(url);
    assert.equal(init?.credentials, "same-origin");
    assert.equal(init?.method, "PUT");
    assert.ok(typeof init?.body === "string");
    assert.deepEqual(JSON.parse(init.body), { status: "saved" });
    return Promise.resolve(
      new Response("{}", {
        status: fail && url.endsWith("21-127") ? 503 : 200,
      }),
    );
  };
  try {
    data.set("cmucourses-saved", '["15-122","15-122","invalid",17]');
    assert.deepEqual(readLocalSaved(), ["15-122"]);
    await setSaved("21-127", true, false);
    assert.equal(requests.length, 0);
    assert.deepEqual(await loadSaved(false, new AbortController().signal), ["15-122", "21-127"]);
    await assert.rejects(importLocalSaved());
    assert.deepEqual(readLocalSaved(), ["21-127"]);
    fail = false;
    await importLocalSaved();
    assert.deepEqual(readLocalSaved(), []);
    assert.deepEqual(requests, [
      "/api/profile/courses/15-122",
      "/api/profile/courses/21-127",
      "/api/profile/courses/21-127",
    ]);
    data.set("cmucourses-saved", "broken json");
    assert.deepEqual(readLocalSaved(), []);
  } finally {
    globalThis.fetch = originalFetch;
    restore();
  }
});

function mockStorage() {
  const originalStorage = Object.getOwnPropertyDescriptor(globalThis, "localStorage");
  const data = new Map<string, string>();
  Object.defineProperty(globalThis, "localStorage", {
    configurable: true,
    value: {
      getItem: (key: string) => data.get(key) ?? null,
      setItem: (key: string, value: string) => data.set(key, value),
    },
  });
  return {
    data,
    restore: () => {
      if (originalStorage) Object.defineProperty(globalThis, "localStorage", originalStorage);
      else Reflect.deleteProperty(globalThis, "localStorage");
    },
  };
}
