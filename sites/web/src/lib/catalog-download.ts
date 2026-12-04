import { checkCatalogResponse } from "./catalog-version";
import type { CatalogVersion } from "./catalog-version";

export class CatalogDownloadError extends Error {
  constructor(member: boolean, cause: unknown) {
    super(
      `The ${member ? "CMU member" : "public"} catalog download was interrupted. Please retry.`,
      { cause },
    );
    this.name = "CatalogDownloadError";
  }
}

async function readCatalog(
  member: boolean,
  version: CatalogVersion,
  cache: RequestCache,
  signal?: AbortSignal,
) {
  signal?.throwIfAborted();
  const path = member ? "/api/catalog/member-binary.gz" : "/api/catalog/binary.gz";
  const response = await fetch(`${path}?hash=${version.gzip_hash}`, {
    credentials: member ? "same-origin" : "omit",
    cache,
    signal,
  });
  checkCatalogResponse(response, member);
  // These endpoints send a gzip file without Content-Encoding. Keep it compressed.
  const bytes = await response.blob();
  signal?.throwIfAborted();
  return bytes;
}

/** Download compressed bytes, with one bounded recovery from a lost connection. */
export async function downloadCatalog(
  member: boolean,
  version: CatalogVersion,
  signal?: AbortSignal,
): Promise<Blob> {
  try {
    return await readCatalog(member, version, "no-store", signal);
  } catch (error) {
    signal?.throwIfAborted();
    if (!(error instanceof TypeError)) throw error;
  }
  try {
    // Bypass the cached representation and replace it with a complete response.
    // Retain credentials and abort handling; never fall back to another audience.
    return await readCatalog(member, version, "reload", signal);
  } catch (error) {
    signal?.throwIfAborted();
    if (error instanceof TypeError) throw new CatalogDownloadError(member, error);
    throw error;
  }
}
