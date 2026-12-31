import type { CourseSection } from "./course-offerings.ts";
import { meetingTime, type ScheduleCourse, type ScheduleItem, weekDays } from "./schedules.ts";

export type Preferences = {
  days: "any" | "fewer" | "spread";
  time: "any" | "early" | "late";
  gaps: "any" | "compact" | "breaks";
};

type Slot = { day: number; start: number; end: number };
type Choice = { id: string; slots: Slot[]; selected: boolean };
type Result = { items: ScheduleItem[]; limited: boolean } | { error: string };

function overlaps(a: Slot, b: Slot) {
  return a.day === b.day && a.start < b.end && b.start < a.end;
}

function sectionSlots(section: CourseSection): Slot[] | null {
  const slots: Slot[] = [];
  for (const meeting of section.meetings) {
    const time = meetingTime(meeting);
    if (!time || time.days.length === 0 || time.days.includes(-1)) return null;
    for (const day of time.days) {
      const slot = { day, start: time.start, end: time.end };
      if (slots.some((other) => overlaps(slot, other))) return null;
      slots.push(slot);
    }
  }
  return slots.toSorted((a, b) => a.day - b.day || a.start - b.start);
}

// Equivalent times have identical effects on every preference. Keep the user's section when several instructors offer the same slot.
function choices(sections: CourseSection[], selected: string[]) {
  const unique = new Map<string, Choice>();
  for (const section of sections) {
    const slots = sectionSlots(section);
    if (slots === null || slots.length === 0) continue;
    const key = JSON.stringify(slots);
    const current = selected.includes(section.id);
    if (!unique.has(key) || current) unique.set(key, { id: section.id, slots, selected: current });
  }
  return [...unique.values()].toSorted((a, b) => Number(b.selected) - Number(a.selected));
}

// Sum the active preference costs. A one-day shift, an hour of start time and an hour of idle time have comparable weight.
function cost(week: Slot[][], preferences: Preferences) {
  let count = 0,
    days = 0,
    gaps = 0,
    load = 0,
    starts = 0;
  for (const meetings of week) {
    if (meetings.length === 0) continue;
    days++;
    count += meetings.length;
    load += meetings.length ** 2;
    const sorted = meetings.toSorted((a, b) => a.start - b.start);
    for (const [i, slot] of sorted.entries()) {
      starts += slot.start;
      if (i === 0) continue;
      const gap = slot.start - sorted[i - 1].end;
      if (preferences.gaps === "compact") gaps += gap;
      if (preferences.gaps === "breaks") gaps += Math.abs(30 - gap);
    }
  }
  let score = gaps / 60;
  if (preferences.days === "fewer") score += days;
  if (preferences.days === "spread") score += load / count;
  if (preferences.time === "early") score += starts / count / 60;
  if (preferences.time === "late") score -= starts / count / 60;
  return score;
}

type Group = { index: number; position: number; options: Choice[] };

function sectionGroups(items: ScheduleItem[], courses: ScheduleCourse[]) {
  const groups: Group[] = [];
  for (const [index, item] of items.entries()) {
    const course = courses.find((c) => c.code === item.course_code);
    if (!course || course.sections.length === 0) {
      return { error: `No sections available for ${item.course_code}.` };
    }
    const kinds = Map.groupBy(course.sections, (section) => section.kind.trim().toLowerCase());
    let position = 0;
    for (const [kind, sections] of kinds) {
      const options = choices(sections, item.section_ids);
      if (options.length === 0) {
        return {
          error: `${course.code} has no ${kind || "section"} with complete, non-overlapping times.`,
        };
      }
      groups.push({ index, position, options });
      position++;
    }
  }
  return groups.toSorted((a, b) => a.options.length - b.options.length);
}

export function optimizeSchedule(
  items: ScheduleItem[],
  courses: ScheduleCourse[],
  preferences: Preferences,
  maxChecks = 100_000,
): Result {
  const groups = sectionGroups(items, courses);
  if ("error" in groups) return groups;
  const { best, limited } = findAssignment(groups, items, preferences, maxChecks);
  if (best) return { items: best, limited };
  return {
    error: limited
      ? "Search limit reached before finding a fit. Try fewer courses."
      : "No conflict-free combination fits all courses this semester.",
  };
}

/** Search the most constrained section types first, backtracking on overlaps.
 * Bound work on the UI thread and only return complete assignments. */
function findAssignment(
  groups: Group[],
  items: ScheduleItem[],
  preferences: Preferences,
  maxChecks: number,
) {
  const week: Slot[][] = weekDays.map(() => []);
  const selected: string[][] = items.map(() => []);
  const keepCurrent = Object.values(preferences).every((value) => value === "any");
  let best: ScheduleItem[] | undefined;
  let bestChanges = Infinity,
    bestCost = Infinity,
    checks = 0;
  const deadline = performance.now() + 100;
  let limited = false;

  function search(depth: number, changes: number) {
    if (depth === groups.length) {
      const score = keepCurrent ? 0 : cost(week, preferences);
      if (score > bestCost || (score === bestCost && changes >= bestChanges)) return;
      bestCost = score;
      bestChanges = changes;
      best = items.map((item, index) => ({ ...item, section_ids: [...selected[index]] }));
      return;
    }
    const { index, position, options } = groups[depth];
    // A group without a current choice adds the same work to every solution.
    // Count only replacements so the first fit can prune unassigned groups.
    const hasSelection = options[0].selected;
    for (const option of options) {
      const nextChanges = changes + Number(hasSelection && !option.selected);
      if (keepCurrent && nextChanges >= bestChanges) break;
      if (++checks > maxChecks || (checks % 256 === 0 && performance.now() >= deadline)) {
        limited = true;
        return;
      }
      if (option.slots.some((slot) => week[slot.day].some((other) => overlaps(slot, other)))) {
        continue;
      }
      for (const slot of option.slots) week[slot.day].push(slot);
      // Keep catalog order independent of the search order.
      selected[index][position] = option.id;
      search(depth + 1, nextChanges);
      for (const slot of option.slots) week[slot.day].pop();
      if (limited) return;
    }
  }
  search(0, 0);
  return { best, limited };
}
