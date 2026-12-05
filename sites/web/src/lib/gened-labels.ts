import type { FilterChoices } from "./search.ts";
import { requirementNavigation } from "./gened-navigation.ts";

// CMU degree/department names: https://www.cmu.edu/hub/legend2.html
const colleges: Record<string, string> = {
  SCS: "School of Computer Science",
  SHS: "Science and Humanities Scholars",
  CIT: "College of Engineering",
  MCS: "Mellon College of Science",
  Dietrich: "Dietrich College",
  CFA: "College of Fine Arts",
  BXA: "Intercollege Degree Programs",
  Tepper: "Tepper School of Business",
  Qatar: "Carnegie Mellon Qatar",
};
const degrees: Record<string, string> = {
  SHS: "Science and Humanities Scholars",
  BHA: "Humanities and Arts",
  BCA: "Computer Science and Arts",
  BCSA: "Computer Science and Arts",
  BSA: "Science and Arts",
  BESA: "Engineering Studies and Arts",
  BA: "Bachelor of Arts",
  CS: "Computer Science",
  CB: "Computational Biology",
  AI: "Artificial Intelligence",
  HCI: "Human-Computer Interaction",
  ROB: "Robotics",
  BSC: "Biological Sciences",
  CMY: "Chemistry",
  MSC: "Mathematical Sciences",
  PHY: "Physics",
};
const entryYear = /\bEY(20[0-9]{2})(?:\s*-\s*(?:EY)?(20[0-9]{2}))?(\+)?/u;
function expandDegrees(value: string): string {
  return value.replaceAll(
    /\b(?:SHS|BHA|BCA|BCSA|BSA|BESA|BA|CS|CB|AI|HCI|ROB|BSC|CMY|MSC|PHY)\b/gu,
    (abbreviation) => degrees[abbreviation] ?? abbreviation,
  );
}
export function collegeLabel(value: string): string {
  return colleges[value] ?? value;
}
export function curriculumLabel(value: string): string {
  const year = entryYear.exec(value);
  const label = expandDegrees(
    value
      .replace(entryYear, "")
      .replaceAll(/general education(?: requirements?| courses)?/giu, "")
      .replaceAll(/university core requirements/giu, "University Core")
      .replaceAll(
        /\b(?:SCS|MCS|CIT|DC|Dietrich College|Mellon College of Science|Carnegie Institute of Technology|Tepper|Qatar)\b/gu,
        "",
      )
      .replaceAll(/\s+/gu, " ")
      .replaceAll(/^[\s-]+|[\s-]+$/gu, "")
      .replaceAll(/\s+-\s+/gu, " / "),
  );
  if (!year) return label.replace(/^\((20[0-9]{2})\)$/u, "$1 curriculum") || value;
  const cohort = `Entered in ${year[1]}${year[2] ? `-${year[2]}` : year[3] ? " or later" : ""}`;
  return [label, cohort].filter(Boolean).join(" / ");
}
export function categoryLabel(value: string): string {
  return expandDegrees(value.replace(/^General Education \/ /u, ""));
}
function newestYear(value: string): number {
  return Math.max(0, ...(value.match(/20[0-9]{2}/gu) ?? []).map(Number));
}
export function compareCurricula(first: string, second: string): number {
  return (
    newestYear(second) - newestYear(first) ||
    Number(/20[0-9]{2}\+/u.test(second)) - Number(/20[0-9]{2}\+/u.test(first)) ||
    curriculumLabel(first).localeCompare(curriculumLabel(second))
  );
}
export function genedLabel(choice: FilterChoices["geneds"][number]): string {
  return `${collegeLabel(choice.college)}: ${curriculumLabel(choice.curriculum)} / ${categoryLabel(choice.category)}`;
}

export function genedChipLabel(choice: FilterChoices["geneds"][number]): string {
  return `${choice.college}: ${requirementNavigation(choice).requirementLabel}`;
}
