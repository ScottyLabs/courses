export const fceLabels = {
  hrs_per_week: "Workload (hrs/wk)",
  interest: "Interest in student learning",
  clarity: "Clear course requirements",
  objectives: "Clear learning objectives",
  feedback: "Helpful feedback",
  importance: "Importance of the subject",
  explanation: "Explains the subject matter",
  respect: "Respect for students",
  overall_teaching: "Teaching rate",
  overall_course: "Course rate",
  response_rate: "Response rate (%)",
} as const;
export type FceMetric = keyof typeof fceLabels;
export type InstructorFce = {
  term: string;
  code: string;
  name: string;
  department: string;
  inCatalog: boolean;
  responses: number | null;
  students: number | null;
  observations: number;
  metrics: Partial<Record<FceMetric, number | null>>;
  weights: Partial<Record<FceMetric, number>>;
};
function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function record(value: unknown): Record<string, unknown> {
  return isRecord(value) ? value : {};
}
function isMetric(value: string): value is FceMetric {
  return Object.hasOwn(fceLabels, value);
}
function number(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}
export function decodeInstructorFce(value: unknown): InstructorFce {
  const row = record(value);
  if (
    typeof row.course_code !== "string" ||
    typeof row.term_id !== "string" ||
    !/^[FSM]\d{2}$/u.test(row.term_id)
  )
    throw new TypeError("Instructor FCE history could not be read.");
  const weights = record(row.weights);
  const metrics: InstructorFce["metrics"] = {};
  const metricWeights: InstructorFce["weights"] = {};
  for (const key of Object.keys(fceLabels).filter((candidate) => isMetric(candidate))) {
    metrics[key] = number(row[key]);
    metricWeights[key] = Math.max(0, number(weights[key]) ?? 0);
  }
  return {
    term: row.term_id,
    code: row.course_code,
    name: typeof row.course_name === "string" ? row.course_name : row.course_code,
    department: typeof row.department === "string" ? row.department : "",
    inCatalog: row.in_catalog === true,
    responses: number(row.n_responses),
    students: number(row.total_students),
    observations: number(row.observations) ?? 0,
    metrics,
    weights: metricWeights,
  };
}

/** Combine precomputed sufficient statistics, preserving each metric's own response count. */
export function aggregateInstructorFces(
  rows: {
    metrics?: InstructorFce["metrics"];
    weights?: InstructorFce["weights"];
    responses?: number | null;
    students?: number | null;
    observations?: number;
  }[],
) {
  const surveys = rows.filter((row) => (row.observations ?? 0) > 0);
  const metrics: InstructorFce["metrics"] = {};
  for (const key of Object.keys(fceLabels).filter((candidate) => isMetric(candidate))) {
    let sum = 0;
    let weight = 0;
    for (const row of surveys) {
      const value = row.metrics?.[key];
      const responses = row.weights?.[key] ?? 0;
      if (typeof value === "number" && Number.isFinite(value) && responses > 0) {
        sum += value * responses;
        weight += responses;
      }
    }
    metrics[key] = weight > 0 ? sum / weight : null;
  }
  const count = (key: "responses" | "students") =>
    surveys.length > 0 && surveys.every((row) => typeof row[key] === "number")
      ? surveys.reduce((sum, row) => sum + (row[key] ?? 0), 0)
      : null;
  const responses = count("responses");
  const students = count("students");
  metrics.response_rate =
    responses !== null && students !== null && students > 0 ? (responses / students) * 100 : null;
  return {
    metrics,
    responses,
    observations: surveys.reduce((sum, row) => sum + (row.observations ?? 0), 0),
  };
}
