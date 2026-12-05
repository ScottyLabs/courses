<script lang="ts">
  import { canAccessMemberData, session } from '$lib/session';
  import { loadCourseFces, filterCourseFces, courseInstructorSummaries, type CourseFce } from '$lib/course-fce';
  import { aggregateInstructorFces, fceLabels, type FceMetric } from '$lib/instructor-fce';
  import { termLabel } from '$lib/course-offerings';
  import InstructorRating from './InstructorRating.svelte';
  import SignInNotice from './SignInNotice.svelte';
  let { code }: { code: string } = $props();
  let rows = $state<CourseFce[]>([]);
  let loading = $state(false);
  let error = $state('');
  let revision = $state(0);
  let semesters = $state('all');
  let seasons = $state('SMF');
  let instructor = $state('');
  let includeTas = $state(false);
  let allMetrics = $state(false);
  const extraMetrics: FceMetric[] = ['interest', 'clarity', 'objectives', 'feedback', 'importance', 'explanation', 'respect'];
  const selected = $derived(filterCourseFces(rows, semesters, seasons, instructor, includeTas));
  const aggregate = $derived(aggregateInstructorFces(selected));
  const summaries = $derived(courseInstructorSummaries(selected));
  const choices = $derived([...new Map(rows.filter(row => includeTas || !row.teachingAssistant).map(row => [row.instructorId || row.instructor, row.instructor])).entries()].toSorted((a, b) => a[1].localeCompare(b[1])));
  const termCount = $derived(new Set(selected.map(row => row.term)).size);
  const number = (value: number | null | undefined, digits = 2) => value == null ? '\u2014' : value.toLocaleString(undefined, {maximumFractionDigits: digits, minimumFractionDigits: digits});
  $effect(() => {
    $session;
    const member = $canAccessMemberData;
    const course = code;
    revision;
    rows = []; error = ''; loading = member;
    if (!member) return;
    const controller = new AbortController();
    void loadCourseFces(course, controller.signal)
      .then(value => { if (!controller.signal.aborted) rows = value; })
      .catch((reason: unknown) => { if (!controller.signal.aborted) error = reason instanceof Error ? reason.message : 'Course evaluations could not be loaded.'; })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    return () => controller.abort();
  });
</script>

<section class="fce-history" aria-label="Course evaluations">
  <h2>Course evaluations</h2>
  {#if !$canAccessMemberData}<SignInNotice message="view instructor evaluations and workload history" />
  {:else if loading}<p class="message" role="status">Loading complete evaluation history...</p>
  {:else if error}<p class="message" role="alert">{error} <button onclick={() => revision++}>Retry</button></p>
  {:else if !rows.length}<p class="message">No evaluations are available for this course in the published catalog.</p>
  {:else}
    <fieldset class="filters"><legend class="sr-only">Filter course evaluations</legend>
      <label>Semesters to show<select bind:value={semesters}><option value="all">All semesters</option><option value="2">Latest 2</option><option value="4">Latest 4</option><option value="6">Latest 6</option></select></label>
      <label>Instructor<select bind:value={instructor}><option value="">All instructors</option>{#each choices as [id, name]}<option value={id}>{name}</option>{/each}</select></label>
      <div class="seasons">{#each [{id:'S', name:'Spring'}, {id:'M', name:'Summer'}, {id:'F', name:'Fall'}] as season}<label><input type="checkbox" checked={seasons.includes(season.id)} onchange={event => seasons = event.currentTarget.checked ? seasons + season.id : seasons.replace(season.id, '')} />{season.name}</label>{/each}</div>
      {#if rows.some(row => row.teachingAssistant)}<label class="check"><input type="checkbox" bind:checked={includeTas} onchange={() => instructor = ''} />Include teaching assistants</label>{/if}
      <label class="check"><input type="checkbox" bind:checked={allMetrics} />Show all FCE metrics</label>
    </fieldset>
    <div class="aggregate">
      <h3>Aggregate Data <span>({termCount} {termCount === 1 ? 'semester' : 'semesters'} shown)</span></h3>
      <div class="metrics">
        <div class="metric"><p>{number(aggregate.metrics.hrs_per_week)} <small>hrs/wk</small></p><span>Workload</span></div>
        <div class="metric"><p><InstructorRating value={aggregate.metrics.overall_teaching} /></p><span>Teaching Rate</span></div>
        <div class="metric"><p><InstructorRating value={aggregate.metrics.overall_course} /></p><span>Course Rate</span></div>
      </div>
    </div>
    {#if !selected.length}<p class="message" role="status">No evaluations match these filters.</p>
    {:else}
      <h3 class="table-title">By instructor</h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to scroll the evaluation columns.) -->
      <div class="table-scroll" role="region" aria-label="FCE summary by instructor" tabindex="0"><table>
        <caption class="sr-only">Response-weighted scores for each instructor under the selected filters.</caption>
        <thead><tr><th scope="col">Instructor</th><th scope="col">Semesters</th><th scope="col">Workload</th><th scope="col">Teaching</th><th scope="col">Course Rate</th><th scope="col">Responses</th><th scope="col">Response Rate</th>{#if allMetrics}{#each extraMetrics as key}<th scope="col">{fceLabels[key]}</th>{/each}{/if}</tr></thead>
        <tbody>{#each summaries as summary}<tr><th scope="row">{#if summary.instructorId}<a href={`/instructors/${encodeURIComponent(summary.instructorId)}`}>{summary.instructor}</a>{:else}{summary.instructor}{/if}{#if summary.teachingAssistant}<small>Teaching assistant</small>{/if}</th><td>{summary.semesters}</td><td>{number(summary.metrics.hrs_per_week)}</td><td>{number(summary.metrics.overall_teaching)}</td><td>{number(summary.metrics.overall_course)}</td><td>{number(summary.responses, 0)}</td><td>{number(summary.metrics.response_rate, 1)}{summary.metrics.response_rate == null ? '' : '%'}</td>{#if allMetrics}{#each extraMetrics as key}<td>{number(summary.metrics[key])}</td>{/each}{/if}</tr>{/each}</tbody>
      </table></div>
      <h3 class="table-title">Semester and section history <span>({selected.length} records)</span></h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to scroll the evaluation columns.) -->
      <div class="table-scroll" role="region" aria-label="Complete section-level FCE history" tabindex="0"><table>
        <caption class="sr-only">Original instructor evaluations, including every available semester and section. Missing values are shown as a dash.</caption>
        <thead><tr><th scope="col">Semester</th><th scope="col">Section</th><th scope="col">Instructor</th><th scope="col">Workload</th><th scope="col">Teaching</th><th scope="col">Course Rate</th><th scope="col">Respondents</th><th scope="col">Students</th><th scope="col">Response Rate</th>{#if allMetrics}{#each extraMetrics as key}<th scope="col">{fceLabels[key]}</th>{/each}{/if}</tr></thead>
        <tbody>{#each selected as row (row.sourceRow)}<tr><td>{termLabel(row.term)}</td><td>{row.section || '\u2014'}</td><th scope="row">{#if row.instructorId}<a href={`/instructors/${encodeURIComponent(row.instructorId)}`}>{row.instructor}</a>{:else}{row.instructor}{/if}{#if row.teachingAssistant}<small>Teaching assistant</small>{/if}</th><td>{number(row.metrics.hrs_per_week)}</td><td>{number(row.metrics.overall_teaching)}</td><td>{number(row.metrics.overall_course)}</td><td>{number(row.responses, 0)}</td><td>{number(row.students, 0)}</td><td>{number(row.metrics.response_rate, 1)}{row.metrics.response_rate == null ? '' : '%'}</td>{#if allMetrics}{#each extraMetrics as key}<td>{number(row.metrics[key])}</td>{/each}{/if}</tr>{/each}</tbody>
      </table></div>
    {/if}
    <p class="note">Scores are weighted by each metric's response count. Response rates use responses divided by enrollment when both counts are complete. Counts represent instructor evaluations; students may evaluate more than one instructor. A dash means no data. Workload is hours per week; other scores are out of 5.</p>
  {/if}
</section>

<style>
  .fce-history { margin-top: 28px; min-width: 0; }
  h2 { font-size: 20px; font-weight: 500; line-height: 28px; margin-bottom: 16px; }
  h3 { font-size: 16px; font-weight: 500; line-height: 24px; }
  h3 span { font-weight: 400; }
  .filters { display: flex; flex-wrap: wrap; align-items: end; gap: 16px 24px; margin-bottom: 20px; }
  label { display: flex; flex-direction: column; gap: 6px; font-size: 13px; line-height: 20px; font-weight: 500; }
  select { max-width: 100%; min-height: 36px; border: 1px solid var(--color-fg-light-gray); border-radius: 6px; padding: 4px 32px 4px 10px; font-size: 14px; }
  .check, .seasons label { flex-direction: row; align-items: center; min-height: 36px; }
  .seasons { display: flex; flex-wrap: wrap; gap: 12px; }
  input { accent-color: var(--color-brand); color: var(--color-brand); border-radius: 4px; }
  .aggregate, .table-scroll { background: var(--color-bg-secondary); border-radius: 6px; padding: 16px; }
  .metrics { display: grid; grid-template-columns: repeat(3,minmax(0,1fr)); gap: 12px; margin-top: 16px; }
  .metric { container-type: inline-size; min-width: 0; background: var(--color-bg-primary); padding: 8px 12px; border-radius: 6px; font-size: 14px; line-height: 24px; }
  .metric p { display: flex; flex-wrap: wrap; align-items: baseline; gap: 4px; font-size: 20px; line-height: 28px; font-weight: 500; }
  .metric small { font-size: 14px; white-space: nowrap; font-weight: 400; }
  .metric > span { color: var(--color-fg-gray); }
  .table-title { margin: 24px 0 8px; }
  .table-scroll { overflow: auto; max-height: 480px; scrollbar-width: thin; scrollbar-color: var(--color-border-strong) var(--color-bg-primary); }
  table { border-collapse: collapse; width: 100%; text-align: left; font-size: 14px; line-height: 24px; font-variant-numeric: tabular-nums; }
  th, td { padding: 4px 20px 4px 0; white-space: nowrap; }
  thead th { font-weight: 700; }
  tbody th { font-weight: 400; }
  th small { display: block; font-size: 12px; color: var(--color-fg-gray); }
  a, button { text-decoration: underline; text-underline-offset: 3px; }
  button { cursor: pointer; }
  .note, .message { margin-top: 12px; font-size: 13px; line-height: 20px; color: var(--color-fg-gray); }
  a:focus-visible, button:focus-visible, input:focus-visible, select:focus-visible, .table-scroll:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media(max-width:560px) { .aggregate, .table-scroll { padding: 12px; } .metrics { gap: 8px; } .metric { padding: 8px; font-size: 12px; } .metric p { font-size: 18px; } .metric small { font-size: 12px; } .filters > label { min-width: 0; max-width: 100%; } }
  @media(pointer:coarse) { .check, .seasons label, select { min-height: 44px; } }
</style>
