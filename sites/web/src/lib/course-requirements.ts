export type Requirement =
  | { kind: "course"; code: string; grade: string }
  | { kind: "text"; text: string }
  | { kind: "group"; operator: "all" | "any"; count: number; children: Requirement[] };

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function object(value: unknown): Record<string, unknown> {
  return isObject(value) ? value : {};
}
function text(value: unknown): string {
  return typeof value === "string" ? value : "";
}
function tree(value: unknown, depth: number): Requirement | null {
  if (depth > 16) return { kind: "text", text: "See full prerequisite text" };
  const node = object(value);
  const rule = object(node.rule);
  const conditions = Array.isArray(rule.conditions) ? rule.conditions.map(object) : [];
  const grade = conditions
    .filter((item) => item.kind === "min_grade")
    .map((item) => text(item.grade))
    .join(", ");
  const children: Requirement[] = conditions.flatMap((item): Requirement[] => {
    if (item.kind === "course" && /^\d{2}-\d{3}$/u.test(text(object(item.course).code))) {
      return [{ kind: "course" as const, code: text(object(item.course).code), grade }];
    }
    if (item.kind === "min_grade")
      return conditions.filter((condition) => condition.kind === "course").length === 1
        ? []
        : [{ kind: "text", text: text(item.rule_text) || `Minimum grade ${text(item.grade)}` }];
    return [{ kind: "text" as const, text: text(item.rule_text) || "Additional requirement" }];
  });
  const nested = (Array.isArray(node.children) ? node.children : [])
    .map((child) => tree(child, depth + 1))
    .filter((child): child is Requirement => child !== null);
  if (nested.length > 0) {
    const operator = rule.operator === "any" ? "any" : "all";
    children.push({
      kind: "group",
      operator,
      count:
        operator === "any" && Number.isSafeInteger(rule.required_count)
          ? Math.max(1, Number(rule.required_count))
          : operator === "any"
            ? 1
            : nested.length,
      children: nested,
    });
  }
  if (children.length === 1) return children[0];
  if (children.length > 1)
    return { kind: "group", operator: "all", count: children.length, children };
  const label = text(rule.label);
  return label && label !== "Prerequisites" ? { kind: "text", text: label } : null;
}

export function parseRequirements(value: unknown, fallback: string): Requirement | null {
  if (value !== null && value !== undefined) {
    const parsed = tree(value, 0);
    if (parsed) return parsed;
  }
  if (!fallback.trim() || /^none[.!]?$/iu.test(fallback.trim())) return null;
  if (/^\d{2}-\d{3}(,\s*\d{2}-\d{3})*$/u.test(fallback.trim())) {
    const children = fallback
      .split(/,\s*/u)
      .map((code) => ({ kind: "course" as const, code: code.trim(), grade: "" }));
    return children.length === 1
      ? children[0]
      : { kind: "group", operator: "all", count: children.length, children };
  }
  return { kind: "text", text: fallback };
}
