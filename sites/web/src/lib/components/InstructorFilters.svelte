<script lang="ts">
  import DesignIcon from './DesignIcon.svelte';
  import type { InstructorHistoryFilters } from '$lib/instructor-history';
  let { filters, courses = [], disabled = false, onfilter, onhide }: {
    filters: InstructorHistoryFilters;
    courses?: { code: string; name: string }[];
    disabled?: boolean;
    onfilter: (filters: InstructorHistoryFilters) => void;
    onhide: () => void;
  } = $props();
  let courseMenu = $state<HTMLDetailsElement>();
  let open = $state(false);
  function toggleCourse(code: string, checked: boolean) {
    onfilter({ ...filters, courses: checked ? [...filters.courses, code] : filters.courses.filter(value => value !== code) });
  }
</script>

<svelte:window onclick={event => { if (event.target instanceof Node && !courseMenu?.contains(event.target)) open = false; }} onkeydown={event => { if (event.key === 'Escape') open = false; }} />
<aside aria-label="Instructor filters">
  <div class="filter-heading"><h2>Filter by</h2><button onclick={onhide}>Hide <DesignIcon name="chevron-left" size={20} /></button></div>
  <fieldset {disabled}>
    <legend>Aggregate FCEs</legend>
    <label class="semester-count">Semesters to show
      <select aria-label="Instructor semesters to show" value={filters.semesters} onchange={event => onfilter({ ...filters, semesters: event.currentTarget.value })}>
        <option value="2">2</option><option value="4">4</option><option value="6">6</option><option value="all">All</option>
      </select>
    </label>
    <div class="seasons">
      {#each [{ id: 'S', name: 'Spring' }, { id: 'M', name: 'Summer' }, { id: 'F', name: 'Fall' }] as season}
        <label><input type="checkbox" checked={filters.seasons.includes(season.id)} onchange={event => onfilter({ ...filters, seasons: event.currentTarget.checked ? [...filters.seasons, season.id].sort().join('') : filters.seasons.replace(season.id, '') })} />{season.name}</label>
      {/each}
    </div>
    {#if courses.length}
      <div class="course-filter">
        <h3>Courses</h3>
        <details bind:this={courseMenu} bind:open>
          <summary>{filters.courses.length ? `${filters.courses.length} selected` : 'All courses'}<DesignIcon name="chevron-down" size={20} /></summary>
          <div class="course-options">
            {#each courses as course (course.code)}<label><input type="checkbox" aria-label={`${course.code} ${course.name}`} checked={filters.courses.includes(course.code)} onchange={event => toggleCourse(course.code, event.currentTarget.checked)} /><span><strong>{course.code}</strong> {course.name}</span></label>{/each}
          </div>
        </details>
        {#if filters.courses.length}<button class="clear" onclick={() => onfilter({ ...filters, courses: [] })}>Show all courses</button>{/if}
      </div>
    {/if}
  </fieldset>
</aside>

<style>
  aside { align-self: start; position: sticky; top: var(--listing-header-offset, 0px); min-width: 0; height: calc(100dvh - var(--listing-header-offset, 0px) - var(--listing-footer-offset, 0px)); overflow-y: auto; border-right: 1px solid var(--color-border); background: var(--color-bg-primary); color: var(--color-fg-black); }
  .filter-heading { display: flex; align-items: center; justify-content: space-between; padding: 22px 28px; border-bottom: 1px solid var(--color-border); min-height: 90px; }
  h2, legend, h3 { font-size: 18px; line-height: 26px; font-weight: 500; }
  .filter-heading button { display: flex; align-items: center; gap: 8px; font-size: 14px; font-weight: 600; cursor: pointer; min-height: 44px; }
  fieldset { min-width: 0; margin: 32px 28px; }
  legend { margin-bottom: 12px; }
  .semester-count { display: flex; align-items: center; justify-content: space-between; gap: 16px; font-size: 14px; line-height: 20px; font-weight: 600; }
  select { flex: 1; min-width: 70px; height: 28px; padding: 2px 26px 2px 12px; border: 1px solid var(--color-fg-light-gray); border-radius: 8px; font-size: 12px; font-weight: 400; }
  .seasons { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 8px; margin-top: 12px; }
  .seasons label { display: flex; align-items: center; gap: 8px; min-height: 32px; font-size: 14px; font-weight: 600; cursor: pointer; }
  input { width: 16px; height: 16px; flex-shrink: 0; border: 1px solid var(--color-fg-light-gray); border-radius: 4px; accent-color: var(--color-brand); color: var(--color-brand); }
  fieldset:disabled { opacity: .6; }
  .course-filter { margin-top: 36px; }
  h3 { margin-bottom: 12px; }
  details { position: relative; }
  summary { display: flex; align-items: center; justify-content: space-between; min-height: 38px; padding: 8px 12px; border: 1px solid var(--color-fg-light-gray); border-radius: 8px; font-size: 14px; cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  .course-options { position: absolute; top: calc(100% + 4px); left: 0; right: 0; z-index: 5; max-height: 300px; overflow-y: auto; padding: 8px; border: 1px solid var(--color-border); border-radius: 8px; background: var(--color-bg-primary); box-shadow: 0 4px 12px #00000014; }
  .course-options label { display: flex; align-items: start; gap: 8px; padding: 8px 4px; font-size: 13px; line-height: 20px; cursor: pointer; }
  .course-options input { margin-top: 2px; }
  .clear { margin-top: 8px; font-size: 13px; text-decoration: underline; cursor: pointer; }
  button:focus-visible, select:focus-visible, input:focus-visible, summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (max-width: 760px) { aside { position: static; height: auto; overflow: visible; min-height: 0; border-right: 0; border-bottom: 1px solid var(--color-border); } .filter-heading { min-height: 60px; padding: 12px 20px; } fieldset { margin: 20px; } }
  @media (pointer: coarse) { select, summary, .seasons label { min-height: 44px; } }
</style>
