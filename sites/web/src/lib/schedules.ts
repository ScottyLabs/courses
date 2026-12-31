import { decodeCourseDetails } from "./course-details.ts";
import {
  decodeCourseOffering,
  type CourseMeeting,
  type CourseSection,
} from "./course-offerings.ts";
import { personal } from "./profile.ts";

export type ScheduleItem = { course_code: string; section_ids: string[] };
export type Schedule = {
  id: string;
  name: string;
  term_id: string;
  items: ScheduleItem[];
  revision?: number;
  share_id?: string | null;
  program_id?: string | null;
};
export type ScheduleCourse = {
  code: string;
  name: string;
  units: number;
  hours: number | null;
  sections: CourseSection[];
};
export async function scheduleCourse(
  code: string,
  term: string,
  member: boolean,
  signal: AbortSignal,
): Promise<ScheduleCourse> {
  const response = await fetch(
    `/api/courses/${encodeURIComponent(code)}?${new URLSearchParams({ term })}`,
    {
      credentials: member ? "same-origin" : "omit",
      cache: "no-store",
      signal,
    },
  );
  if (!response.ok) throw new Error(`Could not load ${code}. Please retry.`);
  const payload: unknown = await response.json();
  const details = decodeCourseDetails(payload, member);
  return {
    code,
    name: details.name,
    units: details.units,
    hours: details.hoursPerWeek,
    sections: decodeCourseOffering(payload, term, member).sections,
  };
}
export function searchScheduleCourses(query: string, term: string, signal: AbortSignal) {
  return personal<{ items: { code: string; name: string; department: string }[] }>(
    `/api/courses?${new URLSearchParams({ search: query, term, page_size: "8" })}`,
    { signal },
  );
}
export function scheduleContent(schedule: Schedule): string {
  return JSON.stringify([
    schedule.name,
    schedule.term_id,
    schedule.items,
    schedule.program_id ?? null,
  ]);
}
export const weekDays = ["M", "T", "W", "R", "F", "S", "U"];
export const dayLabels = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
export function minutes(time: string): number | null {
  const match = /^(\d{1,2}):(\d{2})$/u.exec(time);
  if (!match) return null;
  const hour = Number(match[1]),
    minute = Number(match[2]);
  return hour < 24 && minute < 60 ? hour * 60 + minute : null;
}
export function meetingTime(meeting: CourseMeeting) {
  const start = minutes(meeting.startsAt);
  const end = minutes(meeting.endsAt);
  const days = [...new Set(meeting.days.map((day) => weekDays.indexOf(day)))];
  if (start === null || end === null || end <= start) return null;
  return { start, end, days };
}
export type CalendarEvent = {
  key: string;
  code: string;
  section: string;
  day: number;
  start: number;
  end: number;
  location: string;
  color: number;
  conflict: boolean;
  lane: number;
  lanes: number;
};
/** Lay out connected overlap groups, keeping simultaneous sections visible. */
export function calendarEvents(items: ScheduleItem[], courses: ScheduleCourse[]): CalendarEvent[] {
  const events: CalendarEvent[] = [];
  for (const [color, item] of items.entries()) {
    const course = courses.find((c) => c.code === item.course_code);
    for (const section of course?.sections ?? []) {
      if (!item.section_ids.includes(section.id)) continue;
      section.meetings.forEach((meeting, index) => {
        const time = meetingTime(meeting);
        if (!time) return;
        const { start, end, days } = time;
        for (const day of days) {
          if (day < 0) continue;
          events.push({
            key: `${item.course_code}-${section.id}-${index}-${day}`,
            code: item.course_code,
            section: section.label,
            day,
            start,
            end,
            location: meeting.location,
            color: color % 5,
            conflict: false,
            lane: 0,
            lanes: 1,
          });
        }
      });
    }
  }
  layoutEvents(events);
  return events;
}
function layoutEvents(events: CalendarEvent[]) {
  for (let day = 0; day < 7; day++) {
    const sorted = events
      .filter((e) => e.day === day)
      .toSorted((a, b) => a.start - b.start || a.end - b.end);
    let group: CalendarEvent[] = [],
      groupEnd = 0;
    const finish = () => {
      const lanes = Math.max(1, ...group.map((e) => e.lane + 1));
      for (const event of group) event.lanes = lanes;
      group = [];
    };
    for (const event of sorted) {
      if (event.start >= groupEnd) finish();
      const overlapping = group.filter((e) => e.end > event.start);
      if (overlapping.length > 0) {
        event.conflict = true;
        for (const other of overlapping) other.conflict = true;
      }
      while (overlapping.some((e) => e.lane === event.lane)) event.lane++;
      group.push(event);
      groupEnd = Math.max(...group.map((e) => e.end));
    }
    finish();
  }
}
export function clockLabel(minute: number): string {
  return `${Math.floor(minute / 60) % 12 || 12}:${String(minute % 60).padStart(2, "0")}${minute < 720 ? "am" : "pm"}`;
}

export type FriendSchedule = { friend_id: string; name: string; items: ScheduleItem[] };
