import assert from "node:assert/strict";
import { test } from "node:test";
import {
  calendarEvents,
  minutes,
  scheduleContent,
  type ScheduleCourse,
} from "../src/lib/schedules.ts";

const course: ScheduleCourse = {
  code: "15-122",
  name: "Principles",
  units: 12,
  hours: null,
  sections: [
    {
      id: "a",
      label: "A",
      kind: "Lecture",
      instructors: [],
      meetings: [{ days: ["M", "W", "M"], startsAt: "09:00", endsAt: "10:00", location: "" }],
    },
    {
      id: "b",
      label: "B",
      kind: "Recitation",
      instructors: [],
      meetings: [{ days: ["M"], startsAt: "09:30", endsAt: "10:30", location: "" }],
    },
    {
      id: "c",
      label: "C",
      kind: "",
      instructors: [],
      meetings: [{ days: ["M"], startsAt: "10:00", endsAt: "11:00", location: "" }],
    },
    {
      id: "tba",
      label: "TBA",
      kind: "",
      instructors: [],
      meetings: [{ days: ["S"], startsAt: "", endsAt: "", location: "" }],
    },
  ],
};
void test("calendar includes only selected sections, deduplicates days, and omits TBA times", () => {
  const events = calendarEvents(
    [{ course_code: course.code, section_ids: ["a", "tba"] }],
    [course],
  );
  assert.equal(events.length, 2);
  assert.deepEqual(
    events.map((e) => e.day),
    [0, 2],
  );
  assert.ok(events.every((e) => !e.conflict && e.lanes === 1));
});
void test("connected overlaps share lanes while back-to-back meetings do not conflict", () => {
  const events = calendarEvents(
    [{ course_code: course.code, section_ids: ["a", "b", "c"] }],
    [course],
  );
  const monday = events.filter((e) => e.day === 0);
  assert.ok(monday.every((e) => e.conflict && e.lanes === 2));
  assert.deepEqual(
    monday.map((e) => e.lane),
    [0, 1, 0],
  );
  const adjacent = calendarEvents(
    [{ course_code: course.code, section_ids: ["a", "c"] }],
    [course],
  );
  assert.ok(adjacent.every((e) => !e.conflict && e.lanes === 1));
});
void test("calendar retains weekends and excludes invalid ranges", () => {
  const weekend = {
    ...course,
    sections: [
      {
        ...course.sections[0],
        meetings: [
          { days: ["S", "U", "unknown"], startsAt: "07:00", endsAt: "08:00", location: "" },
          { days: ["M"], startsAt: "12:00", endsAt: "11:00", location: "" },
        ],
      },
    ],
  };
  assert.deepEqual(
    calendarEvents([{ course_code: course.code, section_ids: ["a"] }], [weekend]).map((e) => e.day),
    [5, 6],
  );
  assert.equal(minutes("24:00"), null);
  assert.equal(minutes("09:60"), null);
  assert.equal(minutes("9:30"), 570);
});
void test("share and revision metadata do not mark schedule content dirty", () => {
  const schedule = { id: "one", name: "Plan", term_id: "F26", items: [] };
  assert.equal(
    scheduleContent(schedule),
    scheduleContent({ ...schedule, revision: 2, share_id: "token" }),
  );
  assert.notEqual(scheduleContent(schedule), scheduleContent({ ...schedule, name: "Edited" }));
});
