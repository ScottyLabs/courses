import { totalUnits, type Entry, type Progress } from "./degree-plan.ts";

export type AuditNode = {
  screen_name?: string;
  choices?: AuditNode[];
  constraints?: {
    type: string;
    type_string?: string;
    data: {
      course?: { code: string };
      is_and?: boolean;
      x?: number;
      units?: number;
      courses?: string[];
      depts?: { code: string }[];
      additional_courses?: string[];
      code_start?: string;
      code_end?: string;
      is_atmost?: boolean;
      is_exact?: boolean;
      is_each?: boolean;
      start_usem?: unknown;
      end_usem?: unknown;
      is_units?: boolean;
      units_per_course?: number | null;
      require_all_matching_courses?: boolean;
      all_from_different_choice?: boolean;
      all_from_same_choice?: boolean;
      choice_limit?: number | null;
      inverse?: boolean;
      conditional_course_sets?: {
        courses?: string[];
        is_excluded?: boolean;
        [key: string]: unknown;
      }[];
    };
  }[];
};

type Rule = NonNullable<AuditNode["constraints"]>[number];

function courseSetOptions(
  data: Rule["data"],
  codes: string[],
  review: string[],
  description: string,
) {
  const sets = data.conditional_course_sets ?? [];
  for (const set of sets) {
    if (set.is_excluded !== true) codes.push(...(set.courses ?? []));
  }
  if (
    data.is_atmost === true ||
    data.inverse === true ||
    (data.x ?? 0) <= 0 ||
    sets.length !== 1 ||
    sets.some((set) =>
      Object.entries(set).some(
        ([key, value]) =>
          key !== "courses" && (Array.isArray(value) ? value.length > 0 : Boolean(value)),
      ),
    )
  )
    review.push(description);
}
function rangeOptions(data: Rule["data"], entries: Entry[]) {
  const codes: string[] = [];
  const prefixes = new Set(data.depts?.map((dept) => dept.code));
  const start = data.code_start;
  const end = data.code_end;
  for (const { code } of entries) {
    if (
      prefixes.has(code.slice(0, 2)) ||
      (start !== undefined && end !== undefined && code >= start && code <= end)
    ) {
      codes.push(code);
    }
  }
  codes.push(...(data.additional_courses ?? []));
  return codes;
}

function requiresReview(data: Rule["data"]) {
  return (
    (data.start_usem !== undefined && data.start_usem !== null) ||
    (data.end_usem !== undefined && data.end_usem !== null) ||
    (data.units_per_course ?? 0) > 0 ||
    data.require_all_matching_courses === true ||
    data.all_from_different_choice === true ||
    data.all_from_same_choice === true ||
    (data.choice_limit ?? 0) > 0 ||
    data.is_each === true ||
    data.is_exact === true
  );
}

function readRules(node: AuditNode, entries: Entry[], childCount: number) {
  const review: string[] = [];
  const codes: string[] = [];
  let needed = childCount;
  let minimumCourses = 0;
  let minimum = 0;
  const excluded = new Set<string>();
  for (const rule of node.constraints ?? []) {
    const data = rule.data;
    const description = rule.type_string ?? rule.type;
    if (requiresReview(data)) review.push(description);
    switch (rule.type) {
      case "course":
      case "coursesection":
        if (data.course?.code !== undefined) codes.push(data.course.code);
        needed = 1;
        if (rule.type === "coursesection") review.push(description);
        break;
      case "anyxof":
        if (data.is_and !== true && data.x === 0) review.push(description);
        needed = data.is_and === true ? childCount : (data.x ?? 1);
        break;
      case "minxunits":
        if (data.is_each !== true) minimum = Math.max(minimum, data.units ?? 0);
        break;
      case "minxcourses":
        minimumCourses = data.x ?? 1;
        break;
      case "xfromdepts":
      case "coderange":
        codes.push(...rangeOptions(data, entries));
        review.push(description);
        break;
      case "notcountcourseset":
        for (const code of data.courses ?? []) excluded.add(code);
        review.push(description);
        break;
      case "xfromcourseset":
        courseSetOptions(data, codes, review, description);
        break;
      default:
        if (rule.type !== "cancountungraded") review.push(description);
    }
    if (["xfromcourseset", "xfromdepts", "coderange"].includes(rule.type)) {
      if (data.is_units === true) minimum = Math.max(minimum, data.x ?? 0);
      else needed = data.x ?? 1;
    }
  }
  return { review, codes, needed, minimum, minimumCourses, excluded };
}

function reviewMatches(
  children: Progress[],
  options: string[],
  matches: Entry[],
  needed: number,
  minimum: number,
  minimumCourses: number,
  repeated: number,
) {
  const review: string[] = [];
  if (children.length > 0 && (needed > 1 || minimum > 0) && repeated > 0)
    review.push("Check double counting");
  if (children.length > 0 && minimumCourses > 0 && matches.length < minimumCourses) {
    review.push(`Requires at least ${minimumCourses} distinct courses`);
  }
  if (
    children.length > 0 &&
    (minimum > 0 || minimumCourses > 0) &&
    children.some((child) => child.status !== "Covered" && child.used.length > 0)
  ) {
    review.push("Check whether partial requirements earn credit");
  }
  if (minimum > 0 && matches.some((entry) => entry.units === 0)) {
    review.push("Verify missing or variable units");
  }
  if (children.length === 0 && options.length === 0) {
    review.push("Check eligibility in Stellic");
  }
  if (children.length > 0 && options.length > 0) {
    review.push("Check how course choices apply to subrequirements");
  }
  return review;
}

// Only explicit course lists and quantitative rules can establish coverage.
// Preserve other Stellic conditions for review, including limits and grade rules.
export function evaluate(node: AuditNode, entries: Entry[]): Progress {
  const children = (node.choices ?? []).map((child) => evaluate(child, entries));
  const {
    review,
    codes,
    needed: choices,
    minimum,
    minimumCourses,
    excluded,
  } = readRules(node, entries, children.length);
  const needed = children.length === 0 ? Math.max(choices, minimumCourses) : choices;
  const options = [...new Set(codes)].filter((code) => !excluded.has(code));
  const candidates = children.length > 0 ? children.flatMap((child) => child.used) : options;
  const eligible = new Set(candidates);
  const matches = entries.filter((entry) => eligible.has(entry.code) && !excluded.has(entry.code));
  const matched =
    children.length > 0
      ? children.filter((child) => child.status === "Covered").length
      : matches.length;
  const units = totalUnits(matches);
  review.push(
    ...reviewMatches(
      children,
      options,
      matches,
      needed,
      minimum,
      minimumCourses,
      candidates.length - eligible.size,
    ),
  );
  const possible = children.filter((child) => child.status !== "Open").length;
  const uncertain = review.length > 0 || (matched < needed && possible >= needed);
  const status = uncertain ? "Review" : matched >= needed && units >= minimum ? "Covered" : "Open";
  return {
    label: node.screen_name ?? "Requirement",
    children,
    codes: options,
    matched,
    needed,
    units,
    minimum,
    review,
    used: matches.map((entry) => entry.code),
    status,
  };
}
