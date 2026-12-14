<script lang="ts">
  import { untrack } from 'svelte';
  import type { FriendSchedule } from '$lib/schedules';
  import { searchScheduleCourses } from '$lib/schedules';
  import { queryCatalog } from '$lib/catalog-sqlite';
  import { matchCourseChoices, type CourseChoice } from '$lib/course-choices';

  let { value = $bindable(''), term, disabled = false, fullHistory = false, friendSchedules = [] }: { value?: string; term: string; disabled?: boolean; fullHistory?: boolean; friendSchedules?: FriendSchedule[] } = $props();
  const id = $props.id();
  let query = $state('');
  let choices = $state<CourseChoice[]>([]);
  let loading = $state(false);
  let error = $state('');
  let retry = $state(0);
  let open = $state(false);
  let active = $state(0);
  const matches = $derived(matchCourseChoices(choices, query));
  const expanded = $derived(open && query.trim().length > 0 && !value);

  $effect(() => {
    const semester = term; retry;
    if (fullHistory) return;
    let cancelled = false;
    choices = []; loading = true; error = '';
    const selected = untrack(() => value);
    untrack(() => { value = ''; active = 0; if (selected) { query = selected; open = true; } });
    void queryCatalog(`SELECT code, name, department FROM catalog_courses
      WHERE term_id = '' AND (? = '' OR EXISTS (
        SELECT 1 FROM json_each(json_extract(payload_json, '$.offered_terms')) WHERE value = ?
      )) ORDER BY code`, [semester, semester])
      .then(rows => { if (!cancelled) { choices = rows as CourseChoice[]; if (selected && query === selected && choices.some(course => course.code === selected)) { value = selected; open = false; } } })
      .catch(() => { if (!cancelled) error = 'Course search could not load.'; })
      .finally(() => { if (!cancelled) loading = false; });
    return () => { cancelled = true; };
  });
  $effect(() => {
    if (!fullHistory) return;
    const text = query.trim(), semester = term; retry;
    const controller = new AbortController();
    choices = []; error = ''; loading = false;
    if (!text || !semester || value) return;
    loading = true;
    const timer = setTimeout(() => {
      void searchScheduleCourses(text, semester, controller.signal)
        .then(result => { if (!controller.signal.aborted) choices = result.items; })
        .catch(() => { if (!controller.signal.aborted) error = 'Course search could not load.'; })
        .finally(() => { if (!controller.signal.aborted) loading = false; });
    }, 180);
    return () => { clearTimeout(timer); controller.abort(); };
  });
  $effect(() => { const selected = value; untrack(() => { if (selected || !open) query = selected; }); });
  function choose(course: CourseChoice) {
    value = course.code; query = course.code; open = false;
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') { open = false; return; }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!open) { open = true; active = event.key === 'ArrowDown' ? 0 : Math.max(0, matches.length - 1); }
      else active = (active + (event.key === 'ArrowDown' ? 1 : -1) + Math.max(1, matches.length)) % Math.max(1, matches.length);
      document.getElementById(`${id}-option-${active}`)?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter' && expanded) {
      event.preventDefault();
      if (!loading && !error && matches[active]) choose(matches[active]);
    }
  }
</script>

<div class="course-picker" onfocusout={event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) open = false; }}>
  <label for={id}>Course</label>
  <input id={id} role="combobox" aria-autocomplete="list" aria-expanded={expanded} aria-controls={`${id}-results`}
    aria-activedescendant={expanded && matches[active] ? `${id}-option-${active}` : undefined}
    autocomplete="off" placeholder="Search by code or name" maxlength="128" {disabled} required bind:value={query}
    oninput={() => { value = ''; active = 0; open = true; }} onfocus={() => open = true} onkeydown={keydown} />
  {#if expanded}
    <div class="course-results">
      {#if loading}<p role="status">Searching courses...</p>
      {:else if error}<div role="alert"><p>{error}</p><button type="button" onclick={() => retry++}>Retry search</button></div>
      {:else if !matches.length}<p role="status">No matching courses{term ? ' in this semester' : ''}.</p>{/if}
      <ul id={`${id}-results`} role="listbox" aria-label="Matching courses">
        {#each matches as course, index (course.code)}
          {@const classmates = friendSchedules.filter(friend => friend.items.some(item => item.course_code === course.code))}
          <li id={`${id}-option-${index}`} role="option" aria-selected={active === index}>
            <button type="button" tabindex="-1" class:active={active === index} onpointerdown={event => event.preventDefault()} onclick={() => choose(course)}>
              <span><strong>{course.code}</strong> {course.name}</span>
              <small>{course.department}</small>
              {#if classmates.length}<small>{classmates.map(friend => friend.name).join(', ')}</small>{/if}
            </button>
          </li>
        {/each}
      </ul>
    </div>
  {/if}
</div>
<style>
  .course-picker { position: relative; width: min(100%, 400px); min-width: 0; }
  label { margin-bottom: 5px; }
  input { width: 100%; }
  .course-results { position: absolute; z-index: 20; top: calc(100% + 4px); left: 0; width: 100%; max-height: 300px; overflow-y: auto; padding: 4px; border: 1px solid var(--color-border-strong); border-radius: 6px; background: var(--color-bg-primary); box-shadow: 0 6px 16px #0002; }
  ul { margin: 0; padding: 0; list-style: none; }
  .course-results button { width: 100%; min-height: 44px; padding: 8px 10px; border: 0; border-radius: 4px; text-align: left; }
  .course-results button.active, .course-results button:hover { background: var(--color-bg-secondary); }
  span { display: block; overflow-wrap: anywhere; font-size: 14px; line-height: 20px; }
  strong { margin-right: 4px; font-weight: 600; }
  small { display: block; margin-top: 2px; color: var(--color-fg-gray); font-size: 12px; }
  p { margin: 8px; color: var(--color-fg-gray); font-size: 13px; }
</style>
