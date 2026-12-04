import type { FilterChoices } from "./search.ts";

export function curriculumLabel(value: string): string {
  const label = value
    .replaceAll(/general education(?: requirements?| courses)?/giu, "")
    .replaceAll(/university core requirements/giu, "University Core")
    .replaceAll(
      /\b(?:SCS|MCS|CIT|DC|SHS|Dietrich College|Mellon College of Science|Carnegie Institute of Technology|Tepper|Qatar)\b/gu,
      "",
    )
    .replaceAll(/\s+/gu, " ")
    .replaceAll(/^[\s-]+|[\s-]+$/gu, "")
    .replaceAll(/\s*-\s*/gu, " / ");
  return label || value;
}

export function categoryLabel(value: string): string {
  return value.replace(/^General Education \/ /u, "");
}

export function genedLabel(choice: FilterChoices["geneds"][number]): string {
  return `${choice.college}: ${curriculumLabel(choice.curriculum)} / ${categoryLabel(choice.category)}`;
}
