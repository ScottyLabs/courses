import assert from "node:assert/strict";
import { test } from "node:test";
import type { CourseSection } from "../src/lib/course-offerings.ts";
import { optimizeSchedule, type Preferences } from "../src/lib/schedule-optimizer.ts";
import { calendarEvents, type ScheduleCourse } from "../src/lib/schedules.ts";

const defaults: Preferences = { days: "any", time: "any", gaps: "any" };

function section(
  id: string,
  day: string,
  start: string,
  end: string,
  kind = "Lecture",
): CourseSection {
  return {
    id,
    label: id,
    kind,
    instructors: [],
    meetings: [{ days: [day], startsAt: start, endsAt: end, location: "" }],
  };
}

function course(code: string, ...sections: CourseSection[]): ScheduleCourse {
  return { code, name: code, units: 12, hours: null, sections };
}

function item(course_code: string, ...section_ids: string[]) {
  return { course_code, section_ids };
}

const early = section("A", "M", "09:00", "10:00");
const late = section("B", "M", "11:00", "12:00");
const next = section("C", "M", "10:00", "11:00");

void test("backtracks across courses, checks all meetings and keeps original course order", () => {
  const multi = { ...early, meetings: [...early.meetings, { ...late.meetings[0], days: ["S"] }] };
  const courses = [
    course("15-122", multi, next),
    course("15-150", section("D", "S", "11:15", "12:00"), section("E", "S", "10:30", "11:30")),
  ];
  const items = [item("15-122", "A"), item("15-150", "D")];
  const result = optimizeSchedule(items, courses, defaults);
  assert.ok("items" in result);
  assert.deepEqual(result.items, [item("15-122", "C"), item("15-150", "D")]);
  assert.ok(calendarEvents(result.items, courses).every((e) => !e.conflict));
  assert.deepEqual(items, [item("15-122", "A"), item("15-150", "D")]);
});

void test("chooses one per kind, allows adjacent meetings and preserves equivalent selections", () => {
  const courses = [
    course(
      "15-122",
      early,
      late,
      { ...next, kind: "Recitation" },
      {
        ...next,
        kind: "Recitation",
        id: "D",
      },
    ),
  ];
  const result = optimizeSchedule([item("15-122", "D", "B", "A")], courses, defaults);
  assert.ok("items" in result);
  assert.deepEqual(result.items, [item("15-122", "A", "D")]);
  assert.ok(calendarEvents(result.items, courses).every((e) => !e.conflict));
});

void test("keeps a valid schedule by default and minimizes changes across courses", () => {
  const courses = [
    course("a", early, late),
    course("b", section("D", "M", "09:00", "11:30"), next),
    course("c", section("E", "M", "11:30", "12:00"), section("F", "F", "10:00", "11:00")),
  ];
  const valid = [item("a", "A"), item("b", "C"), item("c", "E")];
  assert.deepEqual(optimizeSchedule(valid, courses, defaults), { items: valid, limited: false });
  assert.deepEqual(optimizeSchedule([valid[0], item("b", "D"), valid[2]], courses, defaults), {
    items: valid,
    limited: false,
  });
});

void test("rejects missing or incomplete times and internal overlaps even on secondary meetings", () => {
  const items = [item("a")];
  for (const meetings of [
    [],
    [...early.meetings, { ...late.meetings[0], startsAt: "TBA" }],
    [{ ...early.meetings[0], days: [] }],
    [{ ...early.meetings[0], days: ["M", "?"] }],
    [{ ...early.meetings[0], endsAt: "08:00" }],
    [...early.meetings, ...early.meetings],
  ]) {
    const invalid = { ...early, meetings };
    const result = optimizeSchedule(items, [course("a", invalid)], defaults);
    assert.ok("error" in result);
    assert.match(result.error, /lecture/u);
    assert.deepEqual(optimizeSchedule(items, [course("a", invalid, late)], defaults), {
      items: [item("a", "B")],
      limited: false,
    });
  }
  assert.ok("error" in optimizeSchedule(items, [], defaults));
  assert.ok("error" in optimizeSchedule(items, [course("a")], defaults));
});

void test("reports impossible combinations without dropping a course or a recitation", () => {
  const recitation = { ...early, id: "R", kind: "Recitation" };
  const result = optimizeSchedule(
    [item("a"), item("b")],
    [course("a", late, recitation), course("b", early)],
    defaults,
  );
  assert.ok("error" in result);
  assert.match(result.error, /No conflict-free/u);
  assert.ok("error" in optimizeSchedule([item("a")], [course("a", early, recitation)], defaults));
});

function preferred(preferences: Partial<Preferences>, ...options: CourseSection[]) {
  const result = optimizeSchedule(
    [item("a"), item("b", options[0].id)],
    [course("a", early), course("b", ...options)],
    { ...defaults, ...preferences },
  );
  assert.ok("items" in result);
  return result.items[1].section_ids;
}

void test("preferences rank feasible combinations ahead of existing selections", () => {
  const friday = section("F", "F", "11:00", "12:00");
  const rest = section("R", "M", "10:30", "11:30");
  assert.deepEqual(preferred({ days: "fewer" }, friday, late), ["B"]);
  assert.deepEqual(preferred({ days: "spread" }, late, friday), ["F"]);
  assert.deepEqual(preferred({ time: "early" }, late, next), ["C"]);
  assert.deepEqual(preferred({ time: "late" }, next, late), ["B"]);
  assert.deepEqual(preferred({ gaps: "compact" }, late, next), ["C"]);
  assert.deepEqual(preferred({ gaps: "breaks" }, next, rest), ["R"]);
});

void test("a bounded search distinguishes incomplete search from proven impossibility", () => {
  const courses = [course("a", early, late), course("b", next)];
  const items = [item("a"), item("b")];
  const preferences = { ...defaults, time: "late" as const };
  const unfinished = optimizeSchedule(items, courses, preferences, 1);
  assert.ok("error" in unfinished);
  assert.match(unfinished.error, /limit/u);
  assert.deepEqual(optimizeSchedule(items, courses, preferences, 2), {
    items: [item("a", "A"), item("b", "C")],
    limited: true,
  });
});
