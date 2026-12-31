import labels from "./data/gened-navigation.json" with { type: "json" };
import type { FilterChoices } from "./search.ts";
export type RequirementNavigation = {
  programs: string[];
  equivalenceKey?: string;
  cohortKey: string;
  cohortLabel: string;
  cohortStart: number;
  cohortKind: string;
  requirementLabel: string;
  requirementPath: string[];
};
type Choice = FilterChoices["geneds"][number];
export type NavigableRequirement = Choice & { navigation: RequirementNavigation };
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function strings(value: unknown): string[] {
  return Array.isArray(value)
    ? value.filter((item): item is string => typeof item === "string")
    : [];
}
const config: Record<string, unknown> = labels;
const curricula = isRecord(config.curricula) ? config.curricula : {};
const aliases = isRecord(config.aliases) ? config.aliases : {};
// nosemgrep: javascript.lang.security.audit.detect-non-literal-regexp.detect-non-literal-regexp
const cleanup = strings(config.cleanupPatterns).map((pattern) => new RegExp(pattern, "giu"));
function shortLabel(value: string) {
  let result = value;
  for (const pattern of cleanup) result = result.replaceAll(pattern, "");
  result = result.replaceAll(/\s+/gu, " ").replaceAll(/^[ -]+|[ -]+$/gu, "");
  const alias = aliases[result];
  return typeof alias === "string" ? alias : result;
}
function scopedPrograms(choice: Choice, defaults: string[]): string[] {
  if (defaults.length > 0 || choice.college !== "SCS") return defaults;
  const codes = isRecord(config.programCodes) ? config.programCodes : {};
  const scope = (choice.category.match(/\([^)]*\)/gu) ?? []).join(" ");
  return Object.entries(codes)
    .flatMap(([code, label]) =>
      typeof label === "string" && new RegExp(`\\b${code}\\b`, "u").test(scope) ? [label] : [],
    )
    .toSorted();
}
/** The shared label catalog also supports already-published databases without navigation metadata. */
export function requirementNavigation(choice: Choice): RequirementNavigation {
  if (choice.navigation) return choice.navigation;
  const value = curricula[choice.curriculum];
  const metadata = isRecord(value) ? value : {};
  const path = choice.category
    .split(" / ")
    .map((part) => shortLabel(part))
    .filter(Boolean);
  return {
    programs: scopedPrograms(choice, strings(metadata.programs)),
    cohortKey:
      typeof metadata.cohortKey === "string" ? metadata.cohortKey : `original:${choice.curriculum}`,
    cohortLabel:
      typeof metadata.cohortLabel === "string" ? metadata.cohortLabel : choice.curriculum,
    cohortStart: typeof metadata.cohortStart === "number" ? metadata.cohortStart : 0,
    cohortKind: typeof metadata.cohortKind === "string" ? metadata.cohortKind : "unspecified",
    requirementLabel: path.at(-1) ?? choice.category,
    requirementPath: path,
  };
}
export function navigableRequirements(choices: Choice[]): NavigableRequirement[] {
  return choices.map((choice) =>
    Object.assign({}, choice, { navigation: requirementNavigation(choice) }),
  );
}
export function programRequirements(
  choices: NavigableRequirement[],
  college: string,
  program: string,
) {
  return choices.filter(
    (choice) =>
      choice.college === college &&
      (choice.navigation.programs.length === 0 || choice.navigation.programs.includes(program)),
  );
}
export function requirementCohorts(choices: NavigableRequirement[]) {
  return [
    ...new Map(
      choices.map(({ navigation }) => [
        navigation.cohortKey,
        {
          key: navigation.cohortKey,
          label: navigation.cohortLabel,
          start: navigation.cohortStart,
        },
      ]),
    ).values(),
  ].toSorted((a, b) => b.start - a.start || a.label.localeCompare(b.label));
}
export function requirementGroups(choices: NavigableRequirement[], search: string) {
  const query = search.trim().toLowerCase();
  const groups = new Map<string, NavigableRequirement[]>();
  const seen = new Set<string>();
  for (const choice of choices) {
    const key = choice.navigation.equivalenceKey ?? choice.id;
    if (seen.has(key)) continue;
    seen.add(key);
    const nav = choice.navigation;
    if (query && ![choice.name, ...nav.requirementPath].join(" ").toLowerCase().includes(query))
      continue;
    const heading = nav.requirementPath.length > 1 ? nav.requirementPath[0] : "Requirements";
    const group = groups.get(heading) ?? [];
    group.push(choice);
    groups.set(heading, group);
  }
  return [...groups]
    .toSorted(([a], [b]) => a.localeCompare(b))
    .map(([heading, items]) => ({
      heading,
      items: items.toSorted((a, b) =>
        a.navigation.requirementLabel.localeCompare(b.navigation.requirementLabel),
      ),
    }));
}
export function decodeRequirementNavigation(value: unknown): RequirementNavigation | undefined {
  if (
    !isRecord(value) ||
    value.version !== 1 ||
    typeof value.cohortKey !== "string" ||
    typeof value.cohortLabel !== "string" ||
    typeof value.cohortStart !== "number" ||
    typeof value.cohortKind !== "string" ||
    typeof value.requirementLabel !== "string"
  )
    return undefined;
  return {
    equivalenceKey: typeof value.equivalenceKey === "string" ? value.equivalenceKey : undefined,
    programs: strings(value.programs),
    cohortKey: value.cohortKey,
    cohortLabel: value.cohortLabel,
    cohortStart: value.cohortStart,
    cohortKind: value.cohortKind,
    requirementLabel: value.requirementLabel,
    requirementPath: strings(value.requirementPath),
  };
}
