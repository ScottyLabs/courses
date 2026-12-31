<script lang="ts">
  import { optimizeSchedule, type Preferences } from '$lib/schedule-optimizer';
  import type { ScheduleCourse, ScheduleItem } from '$lib/schedules';
  import ScheduleListing from './ScheduleListing.svelte';

  let { items, courses, disabled, onapply }: {
    items: ScheduleItem[];
    courses: ScheduleCourse[];
    disabled: boolean;
    onapply: (items: ScheduleItem[]) => void;
  } = $props();

  let open = $state(false);
  let preferences = $state<Preferences>({ days: 'any', time: 'any', gaps: 'any' });
  const result = $derived(open ? optimizeSchedule(items, courses, preferences) : null);
  const preview = $derived(result && 'items' in result ? result.items : null);
  const changes = $derived(preview?.filter((item, index) => {
    const current = items[index].section_ids;
    return current.length !== item.section_ids.length || item.section_ids.some(id => !current.includes(id));
  }) ?? []);

  function labels(code: string, ids: string[]) {
    return courses.find(course => course.code === code)?.sections
      .filter(section => ids.includes(section.id))
      .map(section => [section.kind, section.label].filter(Boolean).join(' ')).join(', ');
  }
</script>

{#if open}
  <section aria-label="Optimize sections">
    <h2>Optimize sections</h2>
    <p>The planner picks one section of each type using complete meeting times. It keeps your current selections when possible.</p>
    <div class="preferences">
      <label>Class days
        <select bind:value={preferences.days}>
          <option value="any">No preference</option>
          <option value="fewer">Fewer days on campus</option>
          <option value="spread">Spread classes out</option>
        </select>
      </label>
      <label>Start times
        <select bind:value={preferences.time}>
          <option value="any">No preference</option>
          <option value="early">Earlier classes</option>
          <option value="late">Later classes</option>
        </select>
      </label>
      <label>Between classes
        <select bind:value={preferences.gaps}>
          <option value="any">No preference</option>
          <option value="compact">Shorter gaps</option>
          <option value="breaks">30-minute breaks</option>
        </select>
      </label>
    </div>
    <div role="status">
      {#if result && 'error' in result}
        <p>{result.error}</p>
      {:else if preview}
        {#if changes.length}
          <strong>Preview · Apply to save these changes</strong>
          <ul>
            {#each changes as item}
              <li>{item.course_code} · {labels(item.course_code, item.section_ids)}</li>
            {/each}
          </ul>
        {:else}
          <p>Your current selections already fit without conflicts.</p>
        {/if}
        {#if result && 'limited' in result && result.limited}
          <p>Search limit reached. Showing the best match found so far.</p>
        {/if}
      {/if}
    </div>
    <div class="actions">
      {#if preview && changes.length}
        <button class="apply" {disabled} onclick={() => {
          if (preview) onapply(preview);
          open = false;
        }}>Apply sections</button>
      {/if}
      <button onclick={() => open = false}>{changes.length ? 'Cancel' : 'Close'}</button>
    </div>
  </section>
{:else}
  <button class="optimize" {disabled} onclick={() => open = true}>Optimize sections</button>
{/if}
<ScheduleListing items={preview ?? items} {courses} />

<style>
  section, .optimize { margin-bottom: 14px; }
  section { padding: 16px; background: var(--color-bg-primary); border: 1px solid var(--color-border); border-radius: 8px; font-size: 13px; }
  p { color: var(--color-fg-gray); margin-top: 4px; }
  .preferences { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 190px), 1fr)); gap: 12px; margin: 16px 0; }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 14px; }
  ul { margin-top: 4px; line-height: 1.6; }
  .apply { background: var(--color-brand); border-color: var(--color-brand); color: var(--color-bg-primary); }
  .apply:hover { background: color-mix(in srgb, var(--color-brand) 90%, black); }
</style>
