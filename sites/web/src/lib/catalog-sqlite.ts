import { browser } from "$app/environment";
import { session } from "$lib/session";
import { get } from "svelte/store";
import { waitForCatalogAudience } from "./catalog-audience";
import type { BindingSpec } from "@sqlite.org/sqlite-wasm";
import searchSql from "./sql/course-search.sql?raw";
import { createCatalogReader } from "./catalog-reader";

export type {
  CatalogCourse,
  CatalogInstructor,
  CatalogPage,
  CatalogPageOptions,
  CatalogTerm,
  CoursePageOptions,
  InstructorPageOptions,
} from "./catalog-reader";

const accessMessages = {
  "sign-in-required": "Sign in with CMU to view this catalog data.",
  "session-unconfirmed": "Your sign-in status could not be confirmed.",
  "cmu-access-required": "Your CMU sign-in needs refreshing to access this catalog data.",
  "member-catalog-unavailable": "The CMU member catalog is unavailable.",
};

export class CatalogAccessError extends Error {
  constructor(readonly code: keyof typeof accessMessages) {
    super(accessMessages[code]);
    this.name = "CatalogAccessError";
  }
}

type CatalogConnection = {
  selectObjects: (sql: string, bind?: BindingSpec) => Promise<unknown[]>;
  close: () => void;
};
type MemberLoad = { request: AbortController; database: Promise<CatalogConnection> };
let publicDatabase: Promise<CatalogConnection> | undefined;
let memberLoad: MemberLoad | undefined;

async function workerCatalog(bytes: Uint8Array): Promise<CatalogConnection> {
  const worker = new Worker(new URL("./catalog-worker.ts", import.meta.url), { type: "module" });
  let nextId = 0;
  let closed = false;
  const pending = new Map<
    number,
    { resolve: (value: unknown[]) => void; reject: (error: Error) => void }
  >();
  const close = () => {
    closed = true;
    worker.terminate();
    for (const callback of pending.values()) callback.reject(new Error("Catalog was closed."));
    pending.clear();
  };
  worker.addEventListener(
    "message",
    (event: MessageEvent<{ id: number; rows?: unknown[]; error?: string }>) => {
      const callback = pending.get(event.data.id);
      pending.delete(event.data.id);
      if (event.data.error === undefined) callback?.resolve(event.data.rows ?? []);
      else callback?.reject(new Error(event.data.error));
    },
  );
  worker.addEventListener("error", () => {
    close();
  });
  const send = (message: object, transfer: Transferable[] = []) =>
    new Promise<unknown[]>((resolve, reject) => {
      if (closed) {
        reject(new Error("Catalog was closed."));
        return;
      }
      const id = nextId++;
      pending.set(id, { resolve, reject });
      worker.postMessage({ id, ...message }, transfer);
    });
  try {
    await send({ bytes: bytes.buffer }, [bytes.buffer]);
    return { selectObjects: (sql, bind) => send({ sql, bind }), close };
  } catch (error) {
    close();
    throw error;
  }
}

function requireMemberAccess() {
  const current = get(session);
  if (current.status === "signed-out") throw new CatalogAccessError("sign-in-required");
  if (current.status !== "signed-in") throw new CatalogAccessError("session-unconfirmed");
  if (!current.canAccessMemberCatalog) throw new CatalogAccessError("cmu-access-required");
}

function requireBrowser() {
  if (!browser) throw new Error("The SQLite catalog is only available in the browser");
}

async function openCatalog(member: boolean, signal?: AbortSignal): Promise<CatalogConnection> {
  const response = await fetch(member ? "/api/catalog/member-binary" : "/api/catalog/binary", {
    credentials: member ? "same-origin" : "omit",
    // Revalidate the content ETag; fetch supplies cached bytes after a 304.
    cache: "no-cache",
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

  // Fetch decodes the gzip response before SQLite reads the bytes.
  const bytes = new Uint8Array(await response.arrayBuffer());
  signal?.throwIfAborted();
  const database = await workerCatalog(bytes);
  if (signal?.aborted === true) {
    database.close();
    signal.throwIfAborted();
  }
  return database;
}

function publicCatalog() {
  publicDatabase ??= openCatalog(false).catch((error: unknown) => {
    publicDatabase = undefined;
    throw error;
  });
  return publicDatabase;
}

function memberCatalog(): MemberLoad {
  if (!memberLoad) {
    const request = new AbortController();
    const database = openCatalog(true, request.signal).catch((error: unknown) => {
      if (memberLoad === load) memberLoad = undefined;
      if (error instanceof CatalogAccessError || request.signal.aborted) throw error;
      throw new CatalogAccessError("member-catalog-unavailable");
    });
    const load = { request, database };
    memberLoad = load;
  }
  return memberLoad;
}

function clearMemberCatalog() {
  const previous = memberLoad;
  memberLoad = undefined;
  previous?.request.abort();
  void previous?.database.then(
    (db) => {
      db.close();
    },
    () => {},
  );
}

export function preloadCatalogs() {
  // A later query retries a failed preload.
  const unsubscribe = session.subscribe((current) => {
    clearMemberCatalog();
    if (current.status === "signed-in" && current.canAccessMemberCatalog) {
      void memberCatalog().database.catch(() => {});
    } else if (
      current.status === "signed-out" ||
      current.status === "unavailable" ||
      (current.status === "signed-in" && !current.canAccessMemberCatalog)
    ) {
      void publicCatalog().catch(() => {});
    }
  });
  window.addEventListener("pagehide", clearMemberCatalog);
  return () => {
    unsubscribe();
    window.removeEventListener("pagehide", clearMemberCatalog);
    clearMemberCatalog();
  };
}

/** Read catalog data from the session-selected snapshot, sharing one worker. */
export async function queryCatalog(sql: string, bind?: BindingSpec) {
  requireBrowser();
  const member = await waitForCatalogAudience(session);
  if (member) return queryMemberCatalog(sql, bind);
  return (await publicCatalog()).selectObjects(sql, bind);
}

/** Run a parameterized query against the authorized CMU member catalog. */
export async function queryMemberCatalog(sql: string, bind?: BindingSpec) {
  requireBrowser();
  requireMemberAccess();
  const load = memberCatalog();
  try {
    const database = await load.database;
    load.request.signal.throwIfAborted();
    const rows = await database.selectObjects(sql, bind);
    load.request.signal.throwIfAborted();
    requireMemberAccess();
    return rows;
  } catch (error) {
    if (load.request.signal.aborted) {
      requireMemberAccess();
      throw new CatalogAccessError("session-unconfirmed");
    }
    throw error;
  }
}

/** Typed catalog reads for use by frontend screens. */
export const {
  listCourses,
  getCourseOffering,
  streamCourses,
  listInstructors,
  streamInstructors,
  listTerms,
  searchCourses,
  listSearchFilters,
} = createCatalogReader(queryCatalog, queryMemberCatalog, searchSql);
