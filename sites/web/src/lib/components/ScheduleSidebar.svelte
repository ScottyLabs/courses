<script lang="ts">
  import { clockLabel, minutes } from '$lib/schedules';
  import type { Schedule, ScheduleCourse, FriendSchedule } from '$lib/schedules';
  let { schedule, courses, readonly = false, disabled = false, friendSchedules = [], onchange }: {
    schedule: Schedule; courses: ScheduleCourse[]; friendSchedules?: FriendSchedule[]; readonly?: boolean; disabled?: boolean;
    onchange?: (schedule: Schedule) => void;
  } = $props();
  function sectionDescription(section: ScheduleCourse['sections'][number]) {
    return [section.kind, ...section.meetings.map(meeting => `${meeting.days.join('') || 'Days TBA'} ${meeting.startsAt || 'TBA'}-${meeting.endsAt || 'TBA'}${meeting.location ? ` · ${meeting.location}` : ''}`), ...section.instructors].filter(Boolean).join(' · ');
  }
  function toggle(code: string, id: string) {
    onchange?.({ ...schedule, items: schedule.items.map(item => item.course_code !== code ? item : {
      ...item, section_ids: item.section_ids.includes(id) ? item.section_ids.filter(s => s !== id) : [...item.section_ids, id],
    }) });
  }
</script>
<div class="course-sections">
  {#each schedule.items as item, index (item.course_code)}
    {@const course = courses.find(c => c.code === item.course_code)}
    {@const classmates = friendSchedules.filter(friend => friend.items.some(i => i.course_code === item.course_code))}
    <section class="course-selection color-{index % 5}">
      <div class="course-title"><a href={`/courses/${encodeURIComponent(item.course_code)}`}>{item.course_code}</a>
        {#if !readonly}<button disabled={disabled} aria-label={`Remove ${item.course_code}`} onclick={() => onchange?.({ ...schedule, items: schedule.items.filter(i => i.course_code !== item.course_code) })}>×</button>{/if}</div>
      <p title={course?.name}>{course?.name || 'Course details unavailable'}</p>
      {#if classmates.length}<p class="course-friends" title={classmates.map(friend => friend.name).join(', ')}>{classmates.map(friend => friend.name).join(', ')}</p>{/if}
      <details open>
        <summary>Sections{#if item.section_ids.length} · {course?.sections.filter(section => item.section_ids.includes(section.id)).map(section => section.label).join(', ') || `${item.section_ids.length} selected`}{/if}</summary>
      <div class="section-grid">
      {#each course?.sections ?? [] as section (section.id)}
        {#if !readonly || item.section_ids.includes(section.id)}
          {@const sectionFriends = classmates.filter(friend => friend.items.some(i => i.course_code === item.course_code && i.section_ids.includes(section.id)))}
          <label class="section-option" class:selected={item.section_ids.includes(section.id)} title={sectionDescription(section)}>
            {#if !readonly}<input type="checkbox" checked={item.section_ids.includes(section.id)} disabled={disabled || (!item.section_ids.includes(section.id) && item.section_ids.length >= 20)} onchange={() => toggle(item.course_code, section.id)} />{/if}
            <span class="section-content"><strong>{section.label}</strong>{#if section.kind}<span class="section-kind"> · {section.kind}</span>{/if}
              {#each section.meetings as meeting}<small>{meeting.days.join('') || 'Days TBA'} {minutes(meeting.startsAt) !== null && minutes(meeting.endsAt) !== null ? `${clockLabel(minutes(meeting.startsAt)!)}-${clockLabel(minutes(meeting.endsAt)!)}` : 'Time TBA'}</small>{:else}<small>Time TBA</small>{/each}
              {#if sectionFriends.length}<small class="section-friends">{sectionFriends.map(friend => friend.name).join(', ')}</small>{/if}
              <span class="sr-only"> {sectionDescription(section)}</span></span>
          </label>
        {/if}
      {/each}
      </div>
      {#if course && !course.sections.length}<small>No sections listed.</small>{/if}
      {#if course && item.section_ids.some(id => !course.sections.some(s => s.id === id))}<small role="alert">A selected section is no longer available. Remove this course and add it again to choose current sections.</small>{/if}
      </details>
    </section>
  {:else}<p class="empty">No courses yet.</p>{/each}
</div>
<style>
  .course-sections { display: grid; gap: 8px; }
  .course-selection { padding: 8px 10px; border-radius: 8px; background: var(--color-bg-secondary); min-width: 0; }
  .color-0 { background: color-mix(in srgb, #0d89be 24%, var(--color-bg-primary)); }
  .color-1 { background: color-mix(in srgb, #9063cd 24%, var(--color-bg-primary)); }
  .color-2 { background: color-mix(in srgb, #d99b29 24%, var(--color-bg-primary)); }
  .color-3 { background: color-mix(in srgb, #29a887 24%, var(--color-bg-primary)); }
  .color-4 { background: color-mix(in srgb, #d56d87 24%, var(--color-bg-primary)); }
  .course-title { display: flex; align-items: center; justify-content: space-between; font-size: 14px; font-weight: 600; }
  .course-title a:hover { text-decoration: underline; }
  .course-title button { width: 24px; height: 24px; min-height: 24px; padding: 0; border: 0; cursor: pointer; font-size: 22px; }
  p { margin: 2px 0 4px; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  small { display: block; font-size: 11px; line-height: 17px; }
  summary { padding: 6px 0; font-size: 12px; font-weight: 600; cursor: pointer; }
  summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  .section-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 145px), 1fr)); gap: 4px; }
  .section-option { display: flex; flex-direction: row; align-items: start; gap: 6px; min-height: 38px; padding: 4px 6px; border: 1px solid transparent; background: var(--color-bg-primary); border-radius: 4px; font-size: 12px; cursor: pointer; }
  .section-option.selected { border-color: var(--color-brand); }
  .section-option strong { overflow-wrap: anywhere; }
  .section-content { min-width: 0; }
  .course-friends { color: var(--color-fg-gray); }
  .section-friends { color: var(--color-brand); font-weight: 600; overflow-wrap: anywhere; }
  .section-kind { font-size: 10px; color: var(--color-fg-gray); }
  input { margin-top: 3px; width: 12px; height: 12px; flex-shrink: 0; accent-color: var(--color-brand); }
  @media (pointer: coarse) { .section-option { min-height: 44px; } .course-title button { min-width: 44px; min-height: 44px; } }
  .empty { color: var(--color-fg-gray); }
  :is(a,button,input):focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
</style>
