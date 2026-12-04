import { CatalogAccessError } from "./catalog-access";

export class CatalogDownloadError extends Error {
  constructor(member: boolean, cause: unknown) {
    super(
      `The ${member ? "CMU member" : "public"} catalog download was interrupted. Please retry.`,
      { cause },
    );
    this.name = "CatalogDownloadError";
  }
}

async function readCatalog(member: boolean, cache: RequestCache, signal?: AbortSignal) {
  signal?.throwIfAborted();
  const response = await fetch(member ? "/api/catalog/member-binary" : "/api/catalog/binary", {
    credentials: member ? "same-origin" : "omit",
    cache,
    signal,
  });
  if (!response.ok) {
    if (member) {
      if (response.status === 401) throw new CatalogAccessError("sign-in-required");
      if (response.status === 403) throw new CatalogAccessError("cmu-access-required");
      throw new CatalogAccessError("member-catalog-unavailable");
    }
    throw new Error(`Catalog download failed (HTTP ${response.status})`);
  }
  // Fetch decodes gzip; reading the body can fail even after receiving HTTP 200.
  const bytes = new Uint8Array(await response.arrayBuffer());
  signal?.throwIfAborted();
  return bytes;
}

/** Keep normal ETag revalidation, but recover once from an interrupted/cached body. */
export async function downloadCatalog(member: boolean, signal?: AbortSignal): Promise<Uint8Array> {
  try {
    return await readCatalog(member, "no-cache", signal);
  } catch (error) {
    signal?.throwIfAborted();
    if (!(error instanceof TypeError)) throw error;
  }
  try {
    // Bypass the cached representation and replace it with a complete response.
    // Retain credentials and abort handling; never fall back to another audience.
    return await readCatalog(member, "reload", signal);
  } catch (error) {
    signal?.throwIfAborted();
    if (error instanceof TypeError) throw new CatalogDownloadError(member, error);
    throw error;
  }
}
