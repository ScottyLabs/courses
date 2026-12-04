import { CatalogAccessError } from "./catalog-access";

export type CatalogVersion = {
  hash: string;
  bytes: number;
  gzip_hash: string;
  gzip_bytes: number;
  audience: "public" | "member";
};

export class CatalogReleaseChanged extends Error {}

export function checkCatalogResponse(response: Response, member: boolean) {
  if (response.ok) return;
  if (member && response.status === 401) throw new CatalogAccessError("sign-in-required");
  if (member && response.status === 403) throw new CatalogAccessError("cmu-access-required");
  if (response.status === 409) throw new CatalogReleaseChanged("Catalog release changed.");
  throw new Error(`Catalog request failed (HTTP ${response.status})`);
}

function validVersion(value: unknown): value is CatalogVersion {
  if (typeof value !== "object" || value === null) return false;
  return (
    "hash" in value &&
    typeof value.hash === "string" &&
    /^[a-f0-9]{64}$/u.test(value.hash) &&
    "gzip_hash" in value &&
    typeof value.gzip_hash === "string" &&
    /^[a-f0-9]{64}$/u.test(value.gzip_hash) &&
    "bytes" in value &&
    Number.isSafeInteger(value.bytes) &&
    Number(value.bytes) > 0 &&
    "gzip_bytes" in value &&
    Number.isSafeInteger(value.gzip_bytes) &&
    Number(value.gzip_bytes) > 0 &&
    "audience" in value &&
    (value.audience === "public" || value.audience === "member") &&
    "format" in value &&
    value.format === "sqlite" &&
    "schema_version" in value &&
    value.schema_version === 1
  );
}

/** A fresh member version check authorizes every read of persistent member bytes. */
export async function catalogVersion(
  member: boolean,
  signal?: AbortSignal,
): Promise<CatalogVersion> {
  const response = await fetch(member ? "/api/catalog/member-version" : "/api/catalog/version", {
    credentials: member ? "same-origin" : "omit",
    cache: "no-store",
    signal,
  });
  checkCatalogResponse(response, member);
  const value: unknown = await response.json();
  signal?.throwIfAborted();
  if (!validVersion(value)) throw new Error("The catalog version response is invalid.");
  if (value.audience !== (member ? "member" : "public")) {
    throw new CatalogAccessError(member ? "sign-in-required" : "session-unconfirmed");
  }
  return value;
}
