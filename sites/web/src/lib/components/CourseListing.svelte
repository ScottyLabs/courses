<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { CourseSummary } from '$lib/search';
  import { newestTerms, termLabel, type OfferingInstructor } from '$lib/course-offerings';
  import { canAccessMemberData, loggedIn, refreshSession } from '$lib/session';
  import DesignIcon from './DesignIcon.svelte';
  import SignInNotice from './SignInNotice.svelte';
  import SemesterPicker from './SemesterPicker.svelte';
  import CourseSections from './CourseSections.svelte';
  import CourseRequirements from './CourseRequirements.svelte';

  let { course, saved, ontoggle, loading = false, saving = false, detail = false, children }: {
    course: CourseSummary; saved: boolean; ontoggle: () => void; loading?: boolean; saving?: boolean;
    detail?: boolean; children?: Snippet;
  } = $props();
  let expanded = $state(false);
  let sectionsOpen = $state(false);
  let semesters = $state<string[]>([]);
  let instructors = $state<OfferingInstructor[]>([]);
  let instructorsLoading = $state(false);
  let instructorsError = $state('');
  let instructorsExpanded = $state(false);
  const orderedTerms = $derived(newestTerms(course.offeredTerms));
  const descriptionId = $derived(`course-description-${course.id}`);

  $effect(() => { course.code; semesters = orderedTerms.slice(0, 1); sectionsOpen = false; expanded = false; });
  $effect(() => { course.code; semesters; instructorsExpanded = false; });
</script>

<article class:detail aria-label={`${course.code} ${course.name}`} aria-busy={loading}>
  <button class="save" class:saved disabled={saving} aria-busy={saving} aria-label={`${saved ? 'Unsave' : 'Save'} ${course.code}`} aria-pressed={saved} onclick={ontoggle}><DesignIcon name="star" size={26} /></button>

  <div class="course-overview">
    <header class="identity">
      {#if detail}<h1><span class="code">{course.code}</span> {course.name}</h1>
      {:else}<h2><a href={`/courses/${encodeURIComponent(course.code)}`}><span class="code">{course.code}</span> {course.name}</a></h2>{/if}
      <p class="department">{course.department}</p>
      {#if $canAccessMemberData}
        <p class="selected-instructors" aria-label="Instructors for selected semesters">
          <span class="instructor-label">Instructors:</span>
          {#if instructorsLoading}<span>Loading...</span>
          {:else if instructorsError}<button onclick={() => sectionsOpen = true}>Unavailable. View sections to retry</button>
          {:else if !semesters.length}<span>Select a semester</span>
          {:else if !instructors.length}<span>Not listed for the selected semesters</span>
          {:else}{#each instructors.length > 3 && !instructorsExpanded ? instructors.slice(0, 2) : instructors as instructor, index}{#if index > 0}<span aria-hidden="true">, </span>{/if}<a href={`/instructors?${new URLSearchParams({ q: instructor.name })}`} title={instructor.terms.map(termLabel).join(', ')}>{instructor.name}</a>{/each}{#if instructors.length > 3}<span aria-hidden="true">, </span><button aria-expanded={instructorsExpanded} aria-label={instructorsExpanded ? `Show fewer instructors for ${course.code}` : `Show all ${instructors.length} instructors for ${course.code}`} onclick={() => instructorsExpanded = !instructorsExpanded}>{instructorsExpanded ? 'Show less' : `${instructors.length - 2} more`}</button>{/if}{/if}
        </p>
      {/if}
    </header>

    <div class="course-facts" aria-label="Course facts">
      <p class="units"><span>{course.units}</span><span>units</span></p>
      {#if $canAccessMemberData}
        <p><span class="metric-label">FCE</span>
          {#if loading}<span class="secondary">Loading...</span>
          {:else if course.overallCourse === null}<span class="secondary">Unavailable</span>
          {:else}<span>{course.overallCourse.toFixed(2)}<span class="metric-suffix"> / 5</span></span>{/if}
        </p>
        <p><DesignIcon name="clock" size={20} />
          {#if loading}<span class="secondary">Loading...</span>
          {:else if course.hoursPerWeek === null}<span class="secondary">Unavailable</span>
          {:else}<span>{course.hoursPerWeek.toFixed(1)}<span class="metric-suffix"> hrs/week</span></span>{/if}
        </p>
      {:else}
        <p class="private-metric"><span class="metric-label">FCE</span>
          {#if $loggedIn}<button onclick={refreshSession}>Refresh sign-in</button>{:else}<a href="/auth/login" data-sveltekit-reload aria-label={`Sign in with CMU to view FCE ratings for ${course.code}`}>Sign in with CMU</a>{/if}
        </p>
        <p class="private-metric"><DesignIcon name="clock" size={20} />
          {#if $loggedIn}<button onclick={refreshSession}>Refresh sign-in</button>{:else}<a href="/auth/login" data-sveltekit-reload aria-label={`Sign in with CMU to view workload for ${course.code}`}>Sign in with CMU</a>{/if}
        </p>
      {/if}
      <SemesterPicker code={course.code} terms={orderedTerms} selected={semesters} onchange={terms => { semesters = terms; sectionsOpen = true; }} />
    </div>

    <div class="requirements">
      <CourseRequirements code={course.code} label="Prerequisites" value={course.prerequisites} tree={course.prerequisiteTree} />
      <CourseRequirements code={course.code} label="Corequisites" value={course.corequisites.join(', ')} />
    </div>

  <div class="description-block">
    <p id={descriptionId} class="description" class:expanded={expanded || detail}>{course.description || 'No description available.'}</p>
    {#if !detail && course.description.length > 180}
      <button class="read-more" aria-expanded={expanded} aria-controls={descriptionId} onclick={() => expanded = !expanded}><DesignIcon name={expanded ? 'chevron-up' : 'chevron-down'} size={18} />{expanded ? 'Show less description' : 'Read full description'}</button>
    {/if}
  </div>
  </div>

  <div class="section-actions">
    <button class="section-toggle" aria-expanded={sectionsOpen} aria-controls={`sections-${course.code}`} disabled={!orderedTerms.length} onclick={() => sectionsOpen = !sectionsOpen}>
      <DesignIcon name={sectionsOpen ? 'chevron-up' : 'chevron-down'} size={18} />{sectionsOpen ? 'Hide sections' : 'View sections'}
    </button>
    {#if !$canAccessMemberData}<SignInNotice compact message="view instructors and class locations" />{/if}
  </div>
  <CourseSections code={course.code} terms={semesters} open={sectionsOpen} oninstructors={(items, pending, error) => { instructors = items; instructorsLoading = pending; instructorsError = error; }} />
  {@render children?.()}
</article>

<style>
  article { position: relative; flex-shrink: 0; min-width: 0; padding: 22px 24px; border: 1px solid var(--color-border-strong); border-radius: 10px; background: var(--color-bg-primary); color: var(--color-fg-black); }
  .course-overview { display: grid; grid-template-columns: minmax(0, 1fr) 188px; column-gap: 24px; row-gap: 8px; padding-right: 36px; }
  .identity { min-width: 0; }
  h1, h2 { margin: 0; font-size: 18px; font-weight: 500; line-height: 26px; overflow-wrap: anywhere; }
  h2 a:hover { text-decoration: underline; text-underline-offset: 3px; }
  .detail { padding: 32px; }
  .detail .course-facts { grid-row: 1 / 3; }
  .detail .description-block { grid-column: 1 / -1; margin-top: 8px; }
  .detail .description { font-size: 16px; line-height: 24px; }
  .code { margin-right: 5px; font-weight: 700; white-space: nowrap; }
  .department { margin: 3px 0 0; color: var(--color-fg-gray); font-size: 14px; font-weight: 500; line-height: 22px; }
  .selected-instructors { margin-top: 4px; font-size: 13px; line-height: 20px; overflow-wrap: anywhere; }
  .instructor-label { margin-right: 4px; color: var(--color-fg-gray); }
  .selected-instructors span[aria-hidden] { margin-right: 4px; }
  .selected-instructors a, .selected-instructors button { text-decoration: underline; text-underline-offset: 3px; }
  .selected-instructors button { cursor: pointer; }
  .save { position: absolute; top: 19px; right: 18px; display: inline-flex; justify-content: center; align-items: center; width: 34px; height: 34px; border-radius: 6px; cursor: pointer; }
  .save:hover, .save.saved { background: var(--color-bg-secondary); }
  .save.saved { outline: 1px solid var(--color-fg-light-gray); }
  .course-facts { grid-column: 2; grid-row: 1 / 4; align-self: start; display: flex; flex-direction: column; align-items: start; gap: 7px; font-size: 15px; font-weight: 500; line-height: 22px; font-variant-numeric: tabular-nums; }
  .course-facts > p { display: flex; align-items: center; gap: 8px; min-height: 22px; margin: 0; }
  .course-facts .units { gap: 5px; font-size: 16px; line-height: 26px; }
  .metric-label { width: 20px; color: var(--color-fg-gray); font-size: 10px; font-weight: 600; }
  .metric-suffix { font-size: 13px; font-weight: 400; }
  .secondary { color: var(--color-fg-gray); font-size: 12px; }
  .private-metric { font-size: 12px; line-height: 20px; }
  .private-metric a, .private-metric button { color: var(--color-fg-black); font-weight: 500; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  .requirements { grid-column: 1; display: flex; flex-wrap: wrap; align-self: start; gap: 4px 24px; font-size: 13px; line-height: 21px; }
  .description-block { grid-column: 1; min-width: 0; }
  .description { display: -webkit-box; -webkit-line-clamp: 3; line-clamp: 3; -webkit-box-orient: vertical; overflow: hidden; font-size: 14px; line-height: 22px; }
  .description.expanded { display: block; }
  .read-more, .section-toggle { display: inline-flex; align-items: center; gap: 5px; color: var(--color-fg-gray); font-size: 12px; font-weight: 500; line-height: 20px; cursor: pointer; }
  .read-more { margin-top: 4px; }
  .read-more:hover, .section-toggle:hover { color: var(--color-fg-black); }
  .section-actions { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 8px 16px; margin-top: 12px; }
  .section-toggle:disabled { opacity: .6; cursor: default; }
  button:focus-visible, a:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (max-width: 1000px) { .course-overview { grid-template-columns: minmax(0, 1fr) 166px; column-gap: 16px; } }
  @media (max-width: 560px) {
    article, .detail { padding: 16px; }
    .save { top: 11px; right: 10px; }
    .course-overview { grid-template-columns: minmax(0, 1fr) 144px; gap: 12px; padding-right: 0; }
    .identity { padding-right: 0; }
    h1, h2 { font-size: 16px; line-height: 24px; }
    .department { font-size: 13px; line-height: 20px; }
    .course-facts { grid-row: 1; font-size: 13px; gap: 6px; }
    .course-facts .units { font-size: 14px; }
    .requirements { grid-column: 1 / -1; flex-direction: column; align-self: start; gap: 4px; }
    .description-block { grid-column: 1 / -1; }
    .description { font-size: 13px; line-height: 20px; -webkit-line-clamp: 4; line-clamp: 4; }
  }
  @media (max-width: 340px) { .course-overview { grid-template-columns: minmax(0, 1fr); padding-right: 30px; } .course-facts { grid-column: 1; grid-row: auto; margin-top: 0; } }
  @media (pointer: coarse) { .save { width: 44px; height: 44px; } .read-more, .section-toggle { min-height: 44px; } }
</style>
