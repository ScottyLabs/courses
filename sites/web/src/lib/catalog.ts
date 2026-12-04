import { openCatalogCache, clearMemberCache } from "./catalog-cache";
import type { CatalogCache } from "./catalog-cache";
import { catalogVersion, CatalogReleaseChanged } from "./catalog-version";
import type { CatalogVersion } from "./catalog-version";
import { downloadCatalog } from "./catalog-download";
import { decodeCatalog, validCatalogBlob } from "./catalog-codec";

export { clearMemberCache };

type OpenCache = () => Promise<CatalogCache | null>;

async function cachedCatalog(
  cache: CatalogCache | null,
  name: string,
  version: CatalogVersion,
  signal?: AbortSignal,
) {
  try {
    const blob = await cache?.read(name);
    signal?.throwIfAborted();
    if (blob && (await validCatalogBlob(blob, version)))
      return await decodeCatalog(blob, version, signal);
  } catch {
    signal?.throwIfAborted();
  }
  await cache?.remove(name).catch(() => {});
  return null;
}

async function loadVersion(member: boolean, openCache: OpenCache, signal?: AbortSignal) {
  // Never read persistent member data until this network authorization succeeds.
  const version = await catalogVersion(member, signal);
  const cache = await openCache().catch(() => null);
  signal?.throwIfAborted();
  const name = `${version.audience}-${version.gzip_hash}.gz`;
  const hit = await cachedCatalog(cache, name, version, signal);
  if (hit) return hit;
  const blob = await downloadCatalog(member, version, signal);
  if (!(await validCatalogBlob(blob, version)))
    throw new Error("Catalog download failed its integrity check. Please retry.");
  const bytes = await decodeCatalog(blob, version, signal);
  await cache
    ?.write(name, blob, signal)
    .then(() => cache.prune(member, name))
    .catch(() => {});
  signal?.throwIfAborted();
  return bytes;
}

/** Persistent compressed files avoid per-response HTTP cache size limits. */
export function createCatalogLoader(openCache: OpenCache = openCatalogCache) {
  return async (member: boolean, signal?: AbortSignal): Promise<Uint8Array> => {
    try {
      return await loadVersion(member, openCache, signal);
    } catch (error) {
      signal?.throwIfAborted();
      if (!(error instanceof CatalogReleaseChanged)) throw error;
      // An atomic release switch between metadata and download needs a fresh key.
      return loadVersion(member, openCache, signal);
    }
  };
}

export const loadCatalog = createCatalogLoader();
