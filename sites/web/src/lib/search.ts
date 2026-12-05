import { decodeCourseDetails } from "./course-details.ts";
import type { RequirementNavigation } from "./gened-navigation.ts";

export type CourseSummary = {
  id: string;
  code: string;
  name: string;
  department: string;
  units: number;
  prerequisites: string;
  prerequisiteTree?: unknown;
  hoursPerWeek: number | null;
  overallCourse: number | null;
  instructors: string[];
  locations: string[];
  corequisites: string[];
  description: string;
  offeredTerms: string[];
};
export type SearchFilters = {
  department: string;
  offeredIn: string;
  level: string;
  minUnits: string;
  maxUnits: string;
  minFce: string;
  maxFce: string;
  gened: string;
  fceSemesters: string;
  fceSeasons: string;
};
export const emptyFilters = (): SearchFilters => ({
  department: "",
  offeredIn: "",
  level: "",
  minUnits: "",
  maxUnits: "",
  minFce: "",
  maxFce: "",
  gened: "",
  fceSemesters: "4",
  fceSeasons: "SMF",
});
const filterKeys = [
  "department",
  "offeredIn",
  "level",
  "minUnits",
  "maxUnits",
  "minFce",
  "maxFce",
  "gened",
  "fceSemesters",
  "fceSeasons",
] as const;
export function isSearchSort(value: string): value is SearchSort {
  return searchSorts.some((sort) => sort === value);
}
export const searchSorts = [
  "relevance",
  "course-id",
  "course-name",
  "units-asc",
  "units-desc",
  "fce-asc",
  "fce-desc",
  "hours-asc",
  "hours-desc",
] as const;
export type SearchSort = (typeof searchSorts)[number];
export type SearchOptions = Partial<SearchFilters> & {
  search?: string;
  sort?: SearchSort;
  audience?: "public" | "member";
  term?: string;
  codes?: string[];
  page?: number;
  pageSize?: number;
  signal?: AbortSignal;
};
export type SearchPage = {
  items: CourseSummary[];
  total: number;
  page: number;
  nextPage: number | null;
  pagerankAvailable: boolean;
  fceHistoryAvailable: boolean;
};
export type FilterChoices = {
  departments: { id: string; name: string }[];
  geneds: {
    id: string;
    name: string;
    college: string;
    curriculum: string;
    category: string;
    eligibilityTerm: string;
    navigation?: RequirementNavigation;
  }[];
};

function filterNumber(text: string, min: number, max: number) {
  if (!text) return null;
  const value = Number(text);
  if (!Number.isFinite(value) || value < min || value > max)
    throw new RangeError("Invalid filter range.");
  return value;
}

function numericFilters(filters: SearchFilters) {
  const minUnits = filterNumber(filters.minUnits, 0, 1000);
  const maxUnits = filterNumber(filters.maxUnits, 0, 1000);
  const minFce = filterNumber(filters.minFce, 0, 5);
  const maxFce = filterNumber(filters.maxFce, 0, 5);
  if (
    (minUnits !== null && maxUnits !== null && minUnits > maxUnits) ||
    (minFce !== null && maxFce !== null && minFce > maxFce)
  )
    throw new RangeError("Minimum must not exceed maximum.");
  const level = filterNumber(filters.level, 0, 900);
  if (level !== null && level % 100 !== 0) throw new RangeError("Invalid course level.");
  if (filters.offeredIn && !["fall", "spring", "summer"].includes(filters.offeredIn))
    throw new TypeError("Invalid season.");
  if (!["2", "4", "6", "all"].includes(filters.fceSemesters))
    throw new TypeError("Invalid FCE window.");
  if (
    !/^[SMF]*$/u.test(filters.fceSeasons) ||
    new Set(filters.fceSeasons).size !== filters.fceSeasons.length
  )
    throw new TypeError("Invalid FCE seasons.");
  return { minUnits, maxUnits, minFce, maxFce, level };
}

function pageOptions(options: SearchOptions) {
  const page = options.page ?? 1;
  const pageSize = options.pageSize ?? 12;
  if (
    !Number.isSafeInteger(page) ||
    page < 1 ||
    page > 1_000_000 ||
    !Number.isSafeInteger(pageSize) ||
    pageSize < 1 ||
    pageSize > 100
  )
    throw new RangeError("Invalid search page.");
  if (
    options.codes &&
    (options.codes.length > 10000 || options.codes.some((code) => !/^\d{2}-\d{3}$/u.test(code)))
  )
    throw new TypeError("Invalid saved course codes.");
  return { page, pageSize };
}

/** Validate once at the repository boundary; UI strings never become SQL syntax. */
export function searchRequest(options: SearchOptions) {
  const defaults = emptyFilters();
  const filters = { ...defaults };
  for (const key of filterKeys) filters[key] = options[key] ?? defaults[key];
  const search = (options.search ?? "").trim().toLowerCase();
  if (search.length > 256) throw new RangeError("Search must be at most 256 characters.");
  const compact = search.replaceAll(/[\s-]/gu, "");
  const tokens = /^\d[\d\s-]*$/u.test(search) ? [compact] : (search.match(/[\p{L}\p{N}]+/gu) ?? []);
  if (tokens.length > 16) throw new RangeError("Use at most 16 search words.");
  const match = tokens.length > 0 ? tokens.map((token) => `"${token}"*`).join(" AND ") : '""';
  const sort = options.sort ?? "relevance";
  if (!searchSorts.includes(sort)) throw new TypeError("Unknown search sort.");
  const member = options.audience === "member";
  if (!member && (filters.minFce || filters.maxFce || /^(fce|hours)-/u.test(sort))) {
    throw new TypeError("FCE filters and sorting require CMU sign-in.");
  }
  const { minUnits, maxUnits, minFce, maxFce, level } = numericFilters(filters);
  const { page, pageSize } = pageOptions(options);
  return {
    search,
    compact,
    match,
    sort,
    member,
    term: options.term ?? "",
    codes: options.codes ?? null,
    department: filters.department || null,
    level,
    offered_in: filters.offeredIn || null,
    min_units: minUnits,
    max_units: maxUnits,
    min_fce: minFce,
    max_fce: maxFce,
    gened: filters.gened || null,
    fce_semesters: filters.fceSemesters === "all" ? 0 : Number(filters.fceSemesters),
    fce_seasons: filters.fceSeasons.split(""),
    fce_season_mask: filters.fceSeasons
      .split("")
      .reduce((mask, season) => mask | ({ S: 1, M: 2, F: 4 }[season] ?? 0), 0),
    page,
    page_size: pageSize,
  };
}

export function decodeSearchPage(value: unknown, member: boolean): SearchPage {
  if (
    typeof value !== "object" ||
    value === null ||
    !("items" in value) ||
    !Array.isArray(value.items) ||
    !("total" in value) ||
    typeof value.total !== "number" ||
    !("page" in value) ||
    typeof value.page !== "number" ||
    !("page_size" in value) ||
    typeof value.page_size !== "number"
  )
    throw new TypeError("Invalid search response.");
  return {
    items: value.items.map((item) => {
      const course = decodeCourseDetails(item, member);
      return { ...course, id: course.code };
    }),
    total: value.total,
    page: value.page,
    nextPage: value.page * value.page_size < value.total ? value.page + 1 : null,
    pagerankAvailable: "pagerank_available" in value && Boolean(value.pagerank_available),
    fceHistoryAvailable: "fce_history_available" in value && Boolean(value.fce_history_available),
  };
}

export function readSearchUrl(params: URLSearchParams) {
  const filters = emptyFilters();
  for (const key of filterKeys) filters[key] = params.get(key) ?? filters[key];
  const sort = params.get("sort") ?? "relevance";
  return {
    filters,
    search: params.get("q") ?? "",
    sort: isSearchSort(sort) ? sort : ("relevance" as const),
    display: params.get("show") === "saved" ? "saved" : "all",
    page: Math.max(1, Math.min(1_000_000, Number(params.get("page")) || 1)),
  };
}
export function writeSearchUrl(state: ReturnType<typeof readSearchUrl>) {
  const params = new URLSearchParams();
  const defaults = emptyFilters();
  if (state.search) params.set("q", state.search);
  for (const key of filterKeys)
    if (state.filters[key] !== defaults[key]) params.set(key, state.filters[key]);
  if (state.sort !== "relevance") params.set("sort", state.sort);
  if (state.display !== "all") params.set("show", state.display);
  if (state.page > 1) params.set("page", String(state.page));
  return params;
}
