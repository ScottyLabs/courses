<script lang="ts">
  import type { Schedule, ScheduleCourse } from '$lib/schedules';
  import { clockLabel, minutes } from '$lib/schedules';
  let { schedule, courses, readonly = false, disabled = false, onchange }: {
    schedule: Schedule; courses: ScheduleCourse[]; readonly?: boolean; disabled?: boolean;
    onchange?: (schedule: Schedule) => void;
  } = $props();
  function toggle(code: string, id: string) {
    onchange?.({ ...schedule, items: schedule.items.map(item => item.course_code !== code ? item : {
      ...item, section_ids: item.section_ids.includes(id) ? item.section_ids.filter(s => s !== id) : [...item.section_ids, id],
    }) });
  }
</script>
<div class="course-sections">
  {#each schedule.items as item, index (item.course_code)}
    {@const course = courses.find(c => c.code === item.course_code)}
    <section class="course-selection color-{index % 5}">
      <div class="course-title"><a href={`/courses/${encodeURIComponent(item.course_code)}`}>{item.course_code}</a>
        {#if !readonly}<button disabled={disabled} aria-label={`Remove ${item.course_code}`} onclick={() => onchange?.({ ...schedule, items: schedule.items.filter(i => i.course_code !== item.course_code) })}>×</button>{/if}</div>
      <p>{course?.name || 'Course details unavailable'}</p>
      <details open>
        <summary>Sections{#if item.section_ids.length} · {item.section_ids.length} selected{/if}</summary>
      {#each course?.sections ?? [] as section (section.id)}
        {#if !readonly || item.section_ids.includes(section.id)}
          <label class="section-option">
            {#if !readonly}<input type="checkbox" checked={item.section_ids.includes(section.id)} disabled={disabled || (!item.section_ids.includes(section.id) && item.section_ids.length >= 20)} onchange={() => toggle(item.course_code, section.id)} />{/if}
            <span><strong>{section.label}</strong>{#if section.kind} · {section.kind}{/if}
              {#each section.meetings as meeting}
                <small>{meeting.days.join('') || 'Days TBA'} {minutes(meeting.startsAt) !== null && minutes(meeting.endsAt) !== null ? `${clockLabel(minutes(meeting.startsAt)!)}-${clockLabel(minutes(meeting.endsAt)!)}` : 'Time TBA'}</small>
              {:else}<small>Time TBA</small>{/each}
              {#if section.instructors.length}<small>{section.instructors.join(', ')}</small>{/if}
            </span>
          </label>
        {/if}
      {/each}
      {#if course && !course.sections.length}<small>No sections listed.</small>{/if}
      {#if course && item.section_ids.some(id => !course.sections.some(s => s.id === id))}<small role="alert">A selected section is no longer available. Remove this course and add it again to choose current sections.</small>{/if}
      </details>
    </section>
  {:else}<p class="empty">No courses yet.</p>{/each}
</div>
<style>
  .course-sections { display: grid; gap: 14px; }
  .course-selection { padding: 12px; border-radius: 10px; background: var(--color-bg-secondary); min-width: 0; }
  .color-0 { background: color-mix(in srgb, #0d89be 24%, var(--color-bg-primary)); }
  .color-1 { background: color-mix(in srgb, #9063cd 24%, var(--color-bg-primary)); }
  .color-2 { background: color-mix(in srgb, #d99b29 24%, var(--color-bg-primary)); }
  .color-3 { background: color-mix(in srgb, #29a887 24%, var(--color-bg-primary)); }
  .color-4 { background: color-mix(in srgb, #d56d87 24%, var(--color-bg-primary)); }
  .course-title { display: flex; align-items: center; justify-content: space-between; font-size: 14px; font-weight: 600; }
  .course-title a:hover { text-decoration: underline; }
  .course-title button { width: 32px; height: 32px; padding: 0; cursor: pointer; font-size: 22px; }
  p { margin: 4px 0 10px; font-size: 13px; overflow-wrap: anywhere; }
  small { display: block; font-size: 11px; line-height: 17px; }
  summary { padding: 6px 0; font-size: 12px; font-weight: 600; cursor: pointer; }
  summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  .section-option { display: flex; flex-direction: row; align-items: start; gap: 9px; margin-top: 6px; padding: 8px; background: var(--color-bg-primary); border-radius: 5px; font-size: 12px; cursor: pointer; }
  input { margin-top: 3px; accent-color: var(--color-brand); }
  .empty { color: var(--color-fg-gray); }
  :is(a,button,input):focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
</style>
