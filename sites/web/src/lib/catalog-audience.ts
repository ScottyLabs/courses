import type { Readable } from "svelte/store";

type CatalogSession = {
  status: string;
  canAccessMemberCatalog?: boolean;
};

/** Resolve identity before choosing a download, without blocking the page shell. */
export function waitForCatalogAudience(session: Readable<CatalogSession>): Promise<boolean> {
  return new Promise((resolve) => {
    let settled = false;
    let unsubscribe: (() => void) | undefined;
    unsubscribe = session.subscribe((current) => {
      if (current.status === "loading") return;
      settled = true;
      resolve(current.status === "signed-in" && current.canAccessMemberCatalog === true);
      unsubscribe?.();
    });
    // Svelte subscriptions emit immediately, before the unsubscribe is assigned.
    if (settled) unsubscribe();
  });
}
