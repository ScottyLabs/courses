import { writeCatalogCache } from "./catalog-cache-write";

export type CatalogCache = {
  read: (name: string) => Promise<Blob | null>;
  write: (name: string, bytes: Blob, signal?: AbortSignal) => Promise<void>;
  remove: (name: string) => Promise<void>;
  prune: (member: boolean, keep?: string) => Promise<void>;
};

const cacheDirectory = "course-catalogs-v1";

export async function openCatalogCache(): Promise<CatalogCache | null> {
  try {
    if (typeof navigator === "undefined" || typeof navigator.storage?.getDirectory !== "function")
      return null;
    const storage = await navigator.storage.getDirectory();
    const root = await storage.getDirectoryHandle(cacheDirectory, { create: true });
    return {
      read: async (name) => {
        try {
          return await (await root.getFileHandle(name)).getFile();
        } catch {
          return null;
        }
      },
      write: (name, bytes, signal) => writeCatalogCache(root, name, bytes, signal),
      remove: async (name) => {
        await root.removeEntry(name).catch(() => {});
      },
      prune: async (member, keep) => {
        const prefix = member ? "member-" : "public-";
        const deletions: Promise<void>[] = [];
        for await (const [name] of root.entries()) {
          if (name.startsWith(prefix) && name !== keep)
            deletions.push(root.removeEntry(name).catch(() => {}));
        }
        await Promise.all(deletions);
      },
    };
  } catch {
    return null;
  }
}

/** Best effort cleanup on sign-out; pagehide only disposes in-memory databases. */
export async function clearMemberCache(openCache = openCatalogCache) {
  const cache = await openCache();
  await cache?.prune(true).catch(() => {});
}
