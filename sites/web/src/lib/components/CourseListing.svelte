<script lang="ts">
  import type { CourseSummary } from '$lib/search';
  import DesignIcon from './DesignIcon.svelte';
  import { canAccessMemberData, loggedIn, refreshSession } from '$lib/session';
  import SignInNotice from './SignInNotice.svelte';

  let { course, saved, ontoggle, loading = false, saving = false }: {
    course: CourseSummary; saved: boolean; ontoggle: () => void; loading?: boolean; saving?: boolean;
  } = $props();
  let semester = $state('');
  let expanded = $state(false);
  const descriptionId = $derived(`course-description-${course.id}`);
  const department = $derived(({
    '15': 'Computer Science', '18': 'Electrical and Computer Engineering', '21': 'Mathematical Sciences'
  } as Record<string, string>)[course.department] || course.department);

  $effect(() => { if (!course.offeredTerms.includes(semester)) semester = course.offeredTerms[0] || ''; });
  $effect(() => { course.code; expanded = false; });

  function termLabel(term: string) {
    const match = /^([FSM])(\d{2}|\d{4})$/.exec(term);
    if (!match) return term;
    const season = ({ F: 'Fall', S: 'Spring', M: 'Summer' } as Record<string, string>)[match[1]];
    return `${season} ${match[2].length === 2 ? `20${match[2]}` : match[2]}`;
  }
</script>

<article aria-label={`${course.code} ${course.name}`} aria-busy={loading}>
  <header class="course-heading">
    <div class="identity">
      <div class="eyebrow"><span class="code">{course.code}</span><span class="department">{department}</span></div>
      <h2>{course.name}</h2>
    </div>
    <button class="save" class:saved disabled={saving} aria-busy={saving} aria-label={`${saved ? 'Unsave' : 'Save'} ${course.code}`} aria-pressed={saved} onclick={ontoggle}><DesignIcon name="star" size={24} /></button>
  </header>

  <div class="course-facts" aria-label="Course facts">
    <p class="units"><span>{course.units}</span><span class="metric-suffix">units</span></p>
    {#if $canAccessMemberData}
      <p>
        {#if loading}<span>Loading FCE...</span>
        {:else if course.overallCourse === null}<span class="secondary">FCE unavailable</span>
        {:else}<span>{course.overallCourse.toFixed(2)}</span><span class="metric-suffix">/5 FCE</span>{/if}
      </p>
      <p>
        {#if loading}<span>Loading workload...</span>
        {:else if course.hoursPerWeek === null}<span class="secondary">Workload unavailable</span>
        {:else}<span>{course.hoursPerWeek.toFixed(1)}</span><span class="metric-suffix">hrs/week</span>{/if}
      </p>
    {:else}
      <p class="private-metric"><span class="metric-label">FCE:</span>
        {#if $loggedIn}<button onclick={refreshSession}>Refresh sign-in</button>{:else}<a href="/auth/login" data-sveltekit-reload aria-label={`Sign in with CMU to view FCE ratings for ${course.code}`}>Sign in with CMU</a>{/if}
      </p>
      <p class="private-metric"><span class="metric-label">Workload:</span>
        {#if $loggedIn}<button onclick={refreshSession}>Refresh sign-in</button>{:else}<a href="/auth/login" data-sveltekit-reload aria-label={`Sign in with CMU to view workload for ${course.code}`}>Sign in with CMU</a>{/if}
      </p>
    {/if}
    <div class="semester"><DesignIcon name="calendar" size={20} />
      <select aria-label={`Semester for ${course.code}`} bind:value={semester} disabled={!course.offeredTerms.length}>
        {#if !course.offeredTerms.length}<option value="">Not listed</option>{/if}
        {#each course.offeredTerms as term}<option value={term}>{termLabel(term)}</option>{/each}
      </select>
    </div>
  </div>

  <div class="description-block">
    <p id={descriptionId} class="description" class:expanded>{course.description || 'No description available.'}</p>
    {#if course.description.length > 180}
      <button class="read-more" aria-expanded={expanded} aria-controls={descriptionId} onclick={() => expanded = !expanded}>{expanded ? 'Show less' : 'Read more'}</button>
    {/if}
  </div>

  <footer class="course-footer">
    <div class="requirements">
      <div class="prerequisites">
        <p><strong>Prerequisites</strong><span>{course.prerequisites || 'None'}</span></p>
        {#if !$loggedIn}<a class="prerequisite-sign-in" href="/auth/login" data-sveltekit-reload>Sign in to check what you've fulfilled</a>{/if}
      </div>
      <p><strong>Corequisites</strong><span>{course.corequisites.length ? course.corequisites.join(', ') : 'None'}</span></p>
    </div>
    {#if $canAccessMemberData}
      <p class="instructors"><strong>Instructors</strong><span>{loading ? 'Loading instructors...' : course.instructors.length ? course.instructors.join(', ') : 'Not available'}</span></p>
      {#if course.locations.length}<p class="instructors"><strong>Class locations</strong><span>{course.locations.join(', ')}</span></p>{/if}
    {:else}
      <SignInNotice compact message="view instructors and class locations" />
    {/if}
  </footer>
</article>

<style>
  article { flex-shrink: 0; min-width: 0; padding: 18px 20px; border: 1px solid var(--color-border-strong); border-radius: 10px; background: var(--color-bg-primary); color: var(--color-fg-black); }
  .course-heading { display: flex; align-items: start; justify-content: space-between; gap: 12px; }
  .identity { min-width: 0; }
  .eyebrow { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 10px; margin-bottom: 4px; font-size: 14px; font-weight: 500; line-height: 22px; }
  .code { font-size: 18px; font-weight: 700; line-height: 24px; color: var(--color-fg-black); white-space: nowrap; }
  .department, .secondary { color: var(--color-fg-gray); }
  h2 { font-size: 18px; font-weight: 500; line-height: 24px; text-wrap: pretty; overflow-wrap: anywhere; }
  .save { display: inline-flex; justify-content: center; align-items: center; flex-shrink: 0; width: 32px; height: 32px; border-radius: 6px; cursor: pointer; }
  .save:hover, .save.saved { background: var(--color-bg-secondary); }
  .save.saved { outline: 1px solid var(--color-fg-light-gray); }
  .course-facts { display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px; margin: 12px 0; font-size: 16px; font-weight: 500; line-height: 22px; font-variant-numeric: tabular-nums; }
  .course-facts > p { display: flex; align-items: center; gap: 6px; min-height: 30px; margin: 0; }
  .metric-suffix { color: var(--color-fg-gray); font-size: 12px; font-weight: 400; line-height: 18px; }
  .course-facts > .units { align-items: baseline; }
  .private-metric { flex-wrap: wrap; font-size: 12px; line-height: 18px; }
  .metric-label { color: var(--color-fg-gray); font-weight: 400; }
  .private-metric a, .private-metric button { color: var(--color-fg-black); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .course-facts :global(svg) { flex-shrink: 0; color: var(--color-fg-black); }
  .semester { display: flex; align-items: center; gap: 6px; margin-left: auto; }
  select { min-width: 0; width: 128px; height: 30px; padding: 4px 30px 4px 10px; border: 1px solid var(--color-fg-light-gray); border-radius: 4px; background: var(--color-bg-primary) url('/design/search/chevron-down.svg') no-repeat right 6px center / 20px; color: var(--color-fg-black); font: inherit; font-size: 12px; cursor: pointer; }
  select:disabled { opacity: .6; cursor: default; }
  select:focus-visible, button:focus-visible, a:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  .description { display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; font-size: 13px; line-height: 20px; }
  .description.expanded { display: block; }
  .read-more { margin-top: 4px; color: var(--color-fg-black); font-size: 12px; font-weight: 600; line-height: 20px; cursor: pointer; }
  .read-more:hover { text-decoration: underline; }
  .course-footer { display: flex; flex-direction: column; gap: 8px; margin-top: 12px; padding-top: 10px; border-top: 1px solid var(--color-border); font-size: 12px; line-height: 20px; }
  .requirements { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); align-items: start; gap: 8px 24px; }
  .requirements p, .instructors { display: grid; grid-template-columns: max-content minmax(0, 1fr); align-items: baseline; gap: 4px 8px; min-width: 0; margin: 0; overflow-wrap: anywhere; }
  .prerequisites { display: flex; flex-direction: column; align-items: start; gap: 2px; min-width: 0; }
  strong { font-weight: 600; }
  .instructors > span { color: var(--color-fg-gray); }
  .prerequisite-sign-in { color: var(--color-fg-gray); font-size: 12px; line-height: 18px; text-decoration: underline; text-underline-offset: 3px; }
  .prerequisite-sign-in:hover { color: var(--color-fg-black); }
  @media (max-width: 760px) { article { padding: 16px; } .course-facts { gap: 8px 16px; } }
  @media (max-width: 480px) {
    .course-facts { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 12px; }
    .course-facts > p { grid-column: 1 / -1; min-height: 24px; }
    .course-facts > .units { grid-column: 1; grid-row: 1; }
    .semester { grid-column: 2; grid-row: 1; margin-left: 0; }
    .requirements { grid-template-columns: minmax(0, 1fr); }
  }
  @media (pointer: coarse) { .save { width: 44px; height: 44px; } select { height: 44px; font-size: 16px; } .read-more { min-height: 44px; } }
</style>
