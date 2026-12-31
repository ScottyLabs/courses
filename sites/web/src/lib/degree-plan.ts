import { parseRequirements, type Requirement } from "./course-requirements.ts";

export type Placement = { term: string; code: string };
export type Entry = Placement & {
  status: "taken" | "taking" | "planned";
  units: number;
};
export type Goal = { label: string; codes: string[]; count: number };
export type DegreePlan = {
  id: string;
  name: string;
  revision: number;
  start: number;
  courses: Placement[];
  programs: string[];
  goals: Goal[];
  units: number;
};
export function emptyPlan(start: number, name = "My plan"): DegreePlan {
  return { id: "", name, revision: 0, start, courses: [], goals: [], programs: [], units: 0 };
}

export function copyPlan(source: DegreePlan, name: string): DegreePlan {
  return { ...structuredClone(source), id: "", name, revision: 0 };
}

export type CatalogCourse = {
  code: string;
  name: string;
  units: number;
  offered: string[];
  prerequisites: string;
  tree: unknown;
};

export function planTerms(start: number) {
  return Array.from({ length: 4 }, (_, i) => {
    const year = start + i;
    const fall = String(year).slice(-2);
    const spring = String(year + 1).slice(-2);
    return [`F${fall}`, `S${spring}`, `M${spring}`];
  }).flat();
}

export function academicYear(term: string) {
  const year = Number(term.slice(1));
  return (year < 100 ? year + 2000 : year) - (term.startsWith("F") ? 0 : 1);
}

export function shortTerm(term: string) {
  return term.replace(/^([FSM])20(\d\d)$/u, "$1$2");
}

export function placeCourses(plan: DegreePlan, history: Entry[], codes: string[], term: string) {
  const existing = new Set([...history, ...plan.courses].map((course) => course.code));
  const additions = [...new Set(codes)].filter((code) => !existing.has(code));
  return [...plan.courses, ...additions.map((code) => ({ code, term }))];
}

// Completed attempts take precedence over current and projected credit, even outside the grid.
export function uniqueEntries(entries: Entry[]) {
  const byCode = new Map<string, Entry>();
  const priority = { taken: 3, taking: 2, planned: 1 };
  for (const entry of entries) {
    const previous = byCode.get(entry.code);
    if (!previous || priority[entry.status] > priority[previous.status]) {
      byCode.set(entry.code, entry);
    }
  }
  return [...byCode.values()];
}

export function totalUnits(entries: Entry[]) {
  return entries.reduce((sum, entry) => sum + entry.units, 0);
}

function meets(rule: Requirement, earlier: Set<string>): boolean {
  if (rule.kind === "text") return false;
  if (rule.kind === "course") return earlier.has(rule.code);
  const matches = rule.children.filter((child) => meets(child, earlier)).length;
  return matches >= (rule.operator === "all" ? rule.children.length : rule.count);
}

const order = (id: string) => academicYear(id) * 3 + "FSM".indexOf(id[0]);

export function warnings(course: CatalogCourse, term: string, entries: Entry[]) {
  const issues: string[] = [];
  const earlier = new Set(
    entries.filter((entry) => order(entry.term) < order(term)).map((entry) => entry.code),
  );
  const rule = parseRequirements(course.tree, course.prerequisites);
  if (rule && !meets(rule, earlier)) {
    issues.push(`Check prerequisites: ${course.prerequisites || "see catalog"}`);
  }
  if (!course.offered.some((id) => shortTerm(id) === term)) {
    issues.push(
      course.offered.some((id) => id[0] === term[0])
        ? "Offering unconfirmed"
        : "No recent offering this season",
    );
  }
  return issues;
}

export type Progress = {
  label: string;
  children: Progress[];
  needed: number;
  matched: number;
  units: number;
  minimum: number;
  codes: string[];
  used: string[];
  review: string[];
  status: "Covered" | "Review" | "Open";
};

export function checkGoal(goal: Goal, entries: Entry[]): Progress {
  const used = entries.filter((entry) => goal.codes.includes(entry.code));
  return {
    label: goal.label,
    codes: goal.codes,
    children: [],
    needed: goal.count,
    minimum: 0,
    units: totalUnits(used),
    matched: used.length,
    used: used.map((entry) => entry.code),
    review: [],
    status: used.length >= goal.count ? "Covered" : "Open",
  };
}

export function checkGoals(goals: Goal[], entries: Entry[]): Progress[] {
  const results = goals.map((goal) => checkGoal(goal, entries));
  const counts = new Map<string, number>();
  for (const item of results) {
    for (const code of item.used) counts.set(code, (counts.get(code) ?? 0) + 1);
  }
  for (const item of results) {
    const shared = item.used.filter((code) => (counts.get(code) ?? 0) > 1);
    if (item.status === "Covered" && item.used.length - shared.length < item.needed) {
      item.status = "Review";
      item.review.push(
        `Also eligible for another custom requirement: ${shared.join(
          ", ",
        )}. Verify double counting.`,
      );
    }
  }
  return results;
}
