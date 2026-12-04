import type { CatalogCache } from "../src/lib/catalog-cache.ts";

async function sha256(blob: Blob) {
  const hash = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
  return [...new Uint8Array(hash)].map((byte) => byte.toString(16).padStart(2, "0")).join("");
}

export async function catalogFixture(audience: "public" | "member", label: string = audience) {
  const plain = new Blob([`SQLite format 3\0${label.repeat(1000)}`]);
  const gzip = await new Response(plain.stream().pipeThrough(new CompressionStream("gzip"))).blob();
  return {
    plain,
    gzip,
    version: {
      hash: await sha256(plain),
      bytes: plain.size,
      gzip_hash: await sha256(gzip),
      gzip_bytes: gzip.size,
      audience,
      format: "sqlite",
      schema_version: 1,
    },
  };
}

export class MemoryCatalogCache implements CatalogCache {
  files = new Map<string, Blob>();
  reads = 0;
  writes = 0;
  read(name: string) {
    this.reads++;
    return Promise.resolve(this.files.get(name) ?? null);
  }
  write(name: string, blob: Blob, signal?: AbortSignal) {
    signal?.throwIfAborted();
    this.writes++;
    this.files.set(name, blob);
    return Promise.resolve();
  }
  remove(name: string) {
    this.files.delete(name);
    return Promise.resolve();
  }
  prune(member: boolean, keep?: string) {
    for (const name of this.files.keys()) {
      if (name.startsWith(member ? "member-" : "public-") && name !== keep) this.files.delete(name);
    }
    return Promise.resolve();
  }
}

export function cacheName(version: { audience: string; gzip_hash: string }) {
  return `${version.audience}-${version.gzip_hash}.gz`;
}

export function requestPath(url: RequestInfo | URL): string {
  if (typeof url === "string") return url;
  return url instanceof URL ? url.href : url.url;
}
