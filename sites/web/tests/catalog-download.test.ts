import assert from "node:assert/strict";
import { test } from "node:test";
import { CatalogAccessError } from "../src/lib/catalog-access.ts";
import { CatalogDownloadError, downloadCatalog } from "../src/lib/catalog-download.ts";

void test("an interrupted HTTP 200 body retries once with a fresh member response", async () => {
  const original = globalThis.fetch;
  const requests: { url: unknown; options?: RequestInit }[] = [];
  globalThis.fetch = (url, options) => {
    requests.push({ url, options });
    if (requests.length === 1) {
      return Promise.resolve(
        new Response(
          new ReadableStream({
            start(controller) {
              controller.error(new TypeError("Load failed"));
            },
          }),
        ),
      );
    }
    return Promise.resolve(new Response("SQLite"));
  };
  try {
    assert.equal(new TextDecoder().decode(await downloadCatalog(true)), "SQLite");
    assert.deepEqual(
      requests.map(({ url, options }) => [url, options?.credentials, options?.cache]),
      [
        ["/api/catalog/member-binary", "same-origin", "no-cache"],
        ["/api/catalog/member-binary", "same-origin", "reload"],
      ],
    );
  } finally {
    globalThis.fetch = original;
  }
});

void test("network retries are bounded and explain the failed download", async () => {
  const original = globalThis.fetch;
  let calls = 0;
  globalThis.fetch = () => {
    calls++;
    return Promise.reject(new TypeError("Load failed"));
  };
  try {
    await assert.rejects(downloadCatalog(false), CatalogDownloadError);
    assert.equal(calls, 2);
  } finally {
    globalThis.fetch = original;
  }
});

void test("authorization failures do not retry or request the public catalog", async () => {
  const original = globalThis.fetch;
  let calls = 0;
  globalThis.fetch = () => {
    calls++;
    return Promise.resolve(new Response(null, { status: 403 }));
  };
  try {
    await assert.rejects(
      downloadCatalog(true),
      (error: unknown) =>
        error instanceof CatalogAccessError && error.code === "cmu-access-required",
    );
    assert.equal(calls, 1);
  } finally {
    globalThis.fetch = original;
  }
});

void test("sign-out aborts a failed download before any retry", async () => {
  const original = globalThis.fetch;
  const request = new AbortController();
  let calls = 0;
  globalThis.fetch = () => {
    calls++;
    request.abort();
    return Promise.reject(new TypeError("Load failed"));
  };
  try {
    await assert.rejects(downloadCatalog(true, request.signal), { name: "AbortError" });
    assert.equal(calls, 1);
  } finally {
    globalThis.fetch = original;
  }
});
