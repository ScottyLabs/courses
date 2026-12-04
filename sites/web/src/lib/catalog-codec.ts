import type { CatalogVersion } from "./catalog-version";

export async function validCatalogBlob(blob: Blob, version: CatalogVersion): Promise<boolean> {
  if (blob.size !== version.gzip_bytes) return false;
  const digest = await crypto.subtle.digest("SHA-256", await blob.arrayBuffer());
  const hash = [...new Uint8Array(digest)]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("");
  return hash === version.gzip_hash;
}

export async function decodeCatalog(blob: Blob, version: CatalogVersion, signal?: AbortSignal) {
  signal?.throwIfAborted();
  const stream = blob.stream().pipeThrough(new DecompressionStream("gzip"));
  const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
  signal?.throwIfAborted();
  if (
    bytes.byteLength !== version.bytes ||
    new TextDecoder().decode(bytes.subarray(0, 16)) !== "SQLite format 3\0"
  ) {
    throw new Error("The catalog file is invalid. Please retry.");
  }
  return bytes;
}
