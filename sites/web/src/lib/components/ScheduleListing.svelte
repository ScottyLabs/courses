<script lang="ts">
  import { calendarEvents, clockLabel, dayLabels, type ScheduleItem, type ScheduleCourse } from '$lib/schedules';
  let { items, courses }: { items: ScheduleItem[]; courses: ScheduleCourse[] } = $props();
  const events = $derived(calendarEvents(items, courses));
  const start = $derived(Math.min(8 * 60, ...events.map(e => Math.floor(e.start / 60) * 60)));
  const end = $derived(Math.max(18 * 60, ...events.map(e => Math.ceil(e.end / 60) * 60)));
  const days = $derived(events.some(e => e.day > 4) ? 7 : 5);
  const hours = $derived(Array.from({ length: (end - start) / 60 }, (_, i) => start + i * 60));
</script>

{#if events.some(e => e.conflict)}<p class="conflicts" role="status">Selected sections overlap.</p>{/if}
<!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard access to the horizontally scrolling calendar.) -->
<div class="calendar-scroll" tabindex="0" role="region" aria-label="Weekly schedule">
  <div class="calendar" style:--days={days} style:min-width={`${days * 140 + 56}px`}>
    <div class="day-heading"><span></span>{#each dayLabels.slice(0, days) as day}<strong>{day}</strong>{/each}</div>
    <div class="week" style:height={`${(end - start) * 1.1}px`}>
      <div class="time-axis">{#each hours as hour}<span style:top={`${(hour - start) * 1.1}px`}>{clockLabel(hour)}</span>{/each}</div>
      {#each dayLabels.slice(0, days) as day, index}
        <div class="day-column" aria-label={day}>
          {#each events.filter(e => e.day === index) as event (event.key)}
            <div class="event color-{event.color}" class:overlap={event.conflict}
              style:top={`${(event.start - start) * 1.1}px`} style:height={`${(event.end - event.start) * 1.1}px`}
              style:left={`${event.lane / event.lanes * 100}%`} style:width={`${100 / event.lanes}%`}
              title={`${event.code} ${event.section} · ${clockLabel(event.start)}-${clockLabel(event.end)}${event.location ? ` · ${event.location}` : ''}${event.conflict ? ' · Overlap' : ''}`}>
              <strong>{event.code} · {event.section}</strong><span>{clockLabel(event.start)}-{clockLabel(event.end)}</span>{#if event.location}<span>{event.location}</span>{/if}
            </div>
          {/each}
        </div>
      {/each}
    </div>
  </div>
</div>
<style>
  .calendar-scroll { overflow-x: auto; background: var(--color-bg-primary); border: 1px solid var(--color-border); }
  .day-heading { display: grid; grid-template-columns: 56px repeat(var(--days), minmax(0, 1fr)); height: 34px; border-bottom: 1px solid var(--color-border); font-size: 12px; text-align: center; align-items: center; }
  .day-heading strong { font-weight: 600; }
  .week { display: grid; grid-template-columns: 56px repeat(var(--days), minmax(0, 1fr)); }
  .time-axis, .day-column { position: relative; }
  .time-axis span { position: absolute; right: 6px; font-size: 10px; color: var(--color-fg-gray); }
  .day-column { border-left: 1px solid var(--color-border); background: repeating-linear-gradient(to bottom, transparent 0, transparent 32px, var(--color-border) 32px, var(--color-border) 33px); }
  .event { position: absolute; overflow: auto; padding: 4px; border: 1px solid var(--color-border-strong); border-radius: 5px; font-size: 11px; line-height: 16px; background: var(--color-bg-secondary); }
  .event strong, .event span { display: block; overflow-wrap: anywhere; }
  .color-0 { background: color-mix(in srgb, #0d89be 24%, var(--color-bg-primary)); }
  .color-1 { background: color-mix(in srgb, #9063cd 24%, var(--color-bg-primary)); }
  .color-2 { background: color-mix(in srgb, #d99b29 24%, var(--color-bg-primary)); }
  .color-3 { background: color-mix(in srgb, #29a887 24%, var(--color-bg-primary)); }
  .color-4 { background: color-mix(in srgb, #d56d87 24%, var(--color-bg-primary)); }
  .overlap { border: 2px dashed var(--color-fg-black); }
  .conflicts { margin: 0 0 12px; font-size: 13px; }
  .calendar-scroll:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
</style>
