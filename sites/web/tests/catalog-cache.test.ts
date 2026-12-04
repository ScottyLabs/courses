import assert from "node:assert/strict";
import { test } from "node:test";
import { clearMemberCache } from "../src/lib/catalog-cache.ts";
import { createCatalogLoader } from "../src/lib/catalog.ts";
import { CatalogAccessError } from "../src/lib/catalog-access.ts";
import {
  catalogFixture,
  cacheName,
  MemoryCatalogCache,
  requestPath,
} from "./catalog-cache-fixture.ts";

void test("repeat member loads check authorization but download compressed bytes only once", async () => {
  const fixture = await catalogFixture("member");
  const original = globalThis.fetch;
  const cache = new MemoryCatalogCache();
  const calls: { path: string; options?: RequestInit }[] = [];
  globalThis.fetch = (url, options) => {
    const path = requestPath(url);
    calls.push({ path, options });
    return Promise.resolve(
      path.endsWith("member-version") ? Response.json(fixture.version) : new Response(fixture.gzip),
    );
  };
  try {
    const load = createCatalogLoader(() => Promise.resolve(cache));
    assert.deepEqual(await load(true), new Uint8Array(await fixture.plain.arrayBuffer()));
    await load(true);
    assert.deepEqual(
      calls.map(({ path }) => path),
      [
        "/api/catalog/member-version",
        `/api/catalog/member-binary.gz?hash=${fixture.version.gzip_hash}`,
        "/api/catalog/member-version",
      ],
    );
    assert.ok(calls.every(({ options }) => options?.credentials === "same-origin"));
    assert.equal(cache.files.get(cacheName(fixture.version))?.size, fixture.gzip.size);
    assert.equal(cache.writes, 1);
  } finally {
    globalThis.fetch = original;
  }
});

void test("cached member bytes are never read after authorization fails", async () => {
  const fixture = await catalogFixture("member");
  const cache = new MemoryCatalogCache();
  cache.files.set(cacheName(fixture.version), fixture.gzip);
  const original = globalThis.fetch;
  globalThis.fetch = () => Promise.resolve(new Response(null, { status: 401 }));
  try {
    await assert.rejects(
      createCatalogLoader(() => Promise.resolve(cache))(true),
      CatalogAccessError,
    );
    assert.equal(cache.reads, 0);
  } finally {
    globalThis.fetch = original;
  }
});

void test("new releases replace obsolete files without deleting the other audience", async () => {
  const before = await catalogFixture("public", "old");
  const after = await catalogFixture("public", "new");
  const member = await catalogFixture("member");
  const cache = new MemoryCatalogCache();
  cache.files.set(cacheName(before.version), before.gzip);
  cache.files.set(cacheName(member.version), member.gzip);
  const original = globalThis.fetch;
  globalThis.fetch = (url) =>
    Promise.resolve(
      requestPath(url).endsWith("version")
        ? Response.json(after.version)
        : new Response(after.gzip),
    );
  try {
    await createCatalogLoader(() => Promise.resolve(cache))(false);
    assert.deepEqual(
      [...cache.files.keys()].toSorted(),
      [cacheName(after.version), cacheName(member.version)].toSorted(),
    );
  } finally {
    globalThis.fetch = original;
  }
});

void test("corrupt compressed cache entries are discarded and repaired", async () => {
  const fixture = await catalogFixture("public");
  const cache = new MemoryCatalogCache();
  cache.files.set(cacheName(fixture.version), new Blob(["corrupt"]));
  const original = globalThis.fetch;
  let downloads = 0;
  globalThis.fetch = (url) => {
    if (requestPath(url).endsWith("version"))
      return Promise.resolve(Response.json(fixture.version));
    downloads++;
    return Promise.resolve(new Response(fixture.gzip));
  };
  try {
    await createCatalogLoader(() => Promise.resolve(cache))(false);
    assert.equal(downloads, 1);
    assert.equal(cache.files.get(cacheName(fixture.version))?.size, fixture.gzip.size);
  } finally {
    globalThis.fetch = original;
  }
});

void test("storage denial and quota exhaustion do not block course loading", async () => {
  const fixture = await catalogFixture("public");
  const original = globalThis.fetch;
  globalThis.fetch = (url) =>
    Promise.resolve(
      requestPath(url).endsWith("version")
        ? Response.json(fixture.version)
        : new Response(fixture.gzip),
    );
  const cache = new MemoryCatalogCache();
  cache.write = () => Promise.reject(new DOMException("Full", "QuotaExceededError"));
  try {
    const [denied, full] = await Promise.all([
      createCatalogLoader(() => Promise.reject(new Error("Storage denied")))(false),
      createCatalogLoader(() => Promise.resolve(cache))(false),
    ]);
    assert.equal(denied.byteLength, fixture.version.bytes);
    assert.equal(full.byteLength, fixture.version.bytes);
  } finally {
    globalThis.fetch = original;
  }
});

void test("a release switch during download refetches metadata before caching", async () => {
  const before = await catalogFixture("public", "old");
  const after = await catalogFixture("public", "new");
  let current = before;
  let versions = 0;
  const cache = new MemoryCatalogCache();
  const original = globalThis.fetch;
  globalThis.fetch = (url) => {
    if (requestPath(url).endsWith("version")) {
      versions++;
      return Promise.resolve(Response.json(current.version));
    }
    if (current === before) {
      current = after;
      return Promise.resolve(new Response(null, { status: 409 }));
    }
    return Promise.resolve(new Response(after.gzip));
  };
  try {
    await createCatalogLoader(() => Promise.resolve(cache))(false);
    assert.equal(versions, 2);
    assert.deepEqual([...cache.files.keys()], [cacheName(after.version)]);
  } finally {
    globalThis.fetch = original;
  }
});

void test("downloads with the wrong checksum never enter the persistent cache", async () => {
  const fixture = await catalogFixture("public");
  const cache = new MemoryCatalogCache();
  const original = globalThis.fetch;
  globalThis.fetch = (url) =>
    Promise.resolve(
      requestPath(url).endsWith("version")
        ? Response.json(fixture.version)
        : new Response("wrong bytes"),
    );
  try {
    await assert.rejects(
      createCatalogLoader(() => Promise.resolve(cache))(false),
      /integrity check/u,
    );
    assert.equal(cache.writes, 0);
  } finally {
    globalThis.fetch = original;
  }
});

void test("sign-out during a cached read aborts before publishing member bytes", async () => {
  const fixture = await catalogFixture("member");
  const cache = new MemoryCatalogCache();
  const request = new AbortController();
  cache.read = () => {
    request.abort();
    return Promise.resolve(fixture.gzip);
  };
  const original = globalThis.fetch;
  globalThis.fetch = () => Promise.resolve(Response.json(fixture.version));
  try {
    await assert.rejects(createCatalogLoader(() => Promise.resolve(cache))(true, request.signal), {
      name: "AbortError",
    });
    assert.equal(cache.writes, 0);
  } finally {
    globalThis.fetch = original;
  }
});

void test("sign-out cleanup removes member files while retaining public files", async () => {
  const cache = new MemoryCatalogCache();
  cache.files.set("public-previous.gz", new Blob(["public"]));
  cache.files.set("member-previous.gz", new Blob(["member"]));
  await clearMemberCache(() => Promise.resolve(cache));
  assert.deepEqual([...cache.files.keys()], ["public-previous.gz"]);
});

void test("an anonymous version response cannot unlock an existing member file", async () => {
  const fixture = await catalogFixture("public");
  const cache = new MemoryCatalogCache();
  const original = globalThis.fetch;
  globalThis.fetch = () => Promise.resolve(Response.json(fixture.version));
  try {
    await assert.rejects(
      createCatalogLoader(() => Promise.resolve(cache))(true),
      CatalogAccessError,
    );
    assert.equal(cache.reads, 0);
    assert.equal(cache.writes, 0);
  } finally {
    globalThis.fetch = original;
  }
});
