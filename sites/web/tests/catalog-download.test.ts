import assert from "node:assert/strict";
import { test } from "node:test";
import type { CatalogVersion } from "../src/lib/catalog-version.ts";
import { CatalogAccessError } from "../src/lib/catalog-access.ts";
import { CatalogDownloadError, downloadCatalog } from "../src/lib/catalog-download.ts";

const version: CatalogVersion = {
  hash: "a".repeat(64),
  gzip_hash: "b".repeat(64),
  bytes: 16,
  gzip_bytes: 32,
  audience: "member",
};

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
    assert.equal(await (await downloadCatalog(true, version)).text(), "SQLite");
    assert.deepEqual(
      requests.map(({ url, options }) => [url, options?.credentials, options?.cache]),
      [
        [`/api/catalog/member-binary.gz?hash=${version.gzip_hash}`, "same-origin", "no-store"],
        [`/api/catalog/member-binary.gz?hash=${version.gzip_hash}`, "same-origin", "reload"],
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
    await assert.rejects(downloadCatalog(false, version), CatalogDownloadError);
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
      downloadCatalog(true, version),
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
    await assert.rejects(downloadCatalog(true, version, request.signal), { name: "AbortError" });
    assert.equal(calls, 1);
  } finally {
    globalThis.fetch = original;
  }
});
