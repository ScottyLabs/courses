<script lang="ts">
  import type { CatalogInstructor } from '$lib/catalog-reader';
  import type { InstructorDetails } from '$lib/instructor-details';
  import type { InstructorHistoryFilters } from '$lib/instructor-history';
  import { instructorHistory } from '$lib/instructor-history';
  import { termLabel } from '$lib/course-offerings';
  import { aggregateInstructorFces, fceLabels, type FceMetric } from '$lib/instructor-fce';
  import InstructorRating from './InstructorRating.svelte';
  let { instructor, details = null, loading = false, error = '', filters, detail = false, href = '', showHistory = true, onretry }: {
    instructor: CatalogInstructor; details?: InstructorDetails | null;
    loading?: boolean; error?: string; filters: InstructorHistoryFilters;
    detail?: boolean; href?: string; showHistory?: boolean; onretry?: () => void;
  } = $props();
  const rows = $derived(details ? instructorHistory(details, filters) : []);
  const semesters = $derived(new Set(rows.map(row => row.term)).size);
  const aggregate = $derived(aggregateInstructorFces(rows));
  const extraMetrics: FceMetric[] = ['interest', 'clarity', 'objectives', 'feedback', 'importance', 'explanation', 'respect'];
  const number = (value: number | null | undefined, digits = 2) => value === null || value === undefined ? '\u2014' : value.toLocaleString(undefined, { maximumFractionDigits: digits, minimumFractionDigits: digits });
  const department = $derived(instructor.department || [...new Set(details?.courses.map(course => course.department).filter(Boolean) ?? [])].join(' · '));
</script>

{#snippet metrics()}
  <div class="metrics" aria-label="Instructor FCE summary">
    <div class="metric"><p class="workload">{number(aggregate.metrics.hrs_per_week)}<small>hrs/wk</small></p><p>Workload</p></div>
    <div class="metric"><p><InstructorRating value={aggregate.metrics.overall_teaching} /></p><p>Teaching Rate</p></div>
    <div class="metric"><p><InstructorRating value={aggregate.metrics.overall_course} /></p><p>Course Rate</p></div>
  </div>
{/snippet}

<article class:detail aria-label={instructor.name} aria-busy={loading}>
  <div class="card-heading">
    <header>
      {#if detail}<h1>{instructor.name}</h1>{:else}<h2><a {href}>{instructor.name}</a></h2>{/if}
      {#if department}<p class="department">{department}</p>{/if}
    </header>
    {#if !detail}{@render metrics()}{/if}
  </div>
  <div class="aggregate">
    <p class="aggregate-label">Aggregate Data <span>({loading ? 'loading...' : `${semesters} ${semesters === 1 ? 'semester' : 'semesters'} shown`})</span></p>
    {#if detail}{@render metrics()}{/if}
  </div>
  {#if showHistory}
    {#if loading}<div class="history-message" role="status">Loading teaching history...</div>
    {:else if error}<div class="history-message" role="alert">{error}{#if onretry} <button onclick={onretry}>Retry</button>{/if}</div>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to scroll the wide history table.) -->
      <div class="history-table" role="region" aria-label={`Teaching history for ${instructor.name}`} tabindex="0">
        <table>
          <caption class="sr-only">Response-weighted instructor FCE history. A dash means no data for that metric.</caption>
          <thead><tr><th scope="col">Semester</th><th scope="col">Course</th><th scope="col">Workload</th><th scope="col">Teaching</th><th scope="col">Course Rate</th><th scope="col">Respondents</th><th scope="col">Response Rate</th></tr></thead>
          <tbody>{#each rows as row (`${row.term}-${row.code}`)}
            <tr><td>{termLabel(row.term)}</td><td>{#if row.inCatalog !== false}<a href={`/?${new URLSearchParams({ q: row.code })}`} title={row.name}>{row.code}</a>{:else}<span title={row.name}>{row.code}</span>{/if}</td><td>{number(row.metrics?.hrs_per_week)}</td><td>{number(row.metrics?.overall_teaching)}</td><td>{number(row.metrics?.overall_course)}</td><td>{number(row.responses, 0)}</td><td>{number(row.metrics?.response_rate, 1)}{row.metrics?.response_rate != null ? '%' : ''}</td></tr>
          {:else}<tr><td colspan="7" class="empty">{!filters.seasons ? 'Select a semester season to see teaching history.' : details?.fceHistory?.length || details?.courses.some(course => course.offerings.length) ? 'No teaching history matches these filters.' : 'Teaching history is not available for this instructor.'}</td></tr>{/each}</tbody>
        </table>
      </div>
    {/if}
  {/if}
  <p class="availability">{aggregate.observations ? `Response-weighted scores · ${aggregate.responses === null ? 'Response count unavailable' : `${aggregate.responses.toLocaleString()} survey responses`}. \u2014 means no data.` : 'Instructor FCE results are not available for these filters. \u2014 means no data.'}</p>
  {#if detail && aggregate.observations > 0}
    <details class="fce-breakdown"><summary>All FCE metrics</summary><dl>{#each extraMetrics as key}<div><dt>{fceLabels[key]}</dt><dd>{number(aggregate.metrics[key])} / 5</dd></div>{/each}</dl></details>
  {/if}
</article>

<style>
  article { min-width: 0; padding: 32px; border: 1px solid var(--color-border-strong); border-radius: 10px; background: var(--color-bg-primary); color: var(--color-fg-black); }
  .card-heading { display: grid; grid-template-columns: minmax(130px, .5fr) minmax(0, 2.5fr); gap: 40px; align-items: start; margin-bottom: 24px; }
  .detail .card-heading { display: block; margin-bottom: 16px; }
  h1, h2 { font-size: 20px; font-weight: 500; line-height: 28px; overflow-wrap: anywhere; }
  h2 a:hover { text-decoration: underline; text-underline-offset: 3px; }
  h2 a { display: inline-block; }
  .department { margin-top: 4px; color: var(--color-fg-gray); font-size: 16px; line-height: 24px; overflow-wrap: anywhere; }
  .metrics { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 12px; }
  .metric { container-type: inline-size; min-width: 0; min-height: 61px; padding: 4px 12px; border: 1px solid var(--color-fg-light-gray); border-radius: 6px; background: var(--color-bg-primary); font-size: 16px; line-height: 24px; }
  .metric > p:first-child { font-size: 20px; font-weight: 500; line-height: 28px; }
  .workload { display: flex; flex-wrap: wrap; align-items: baseline; column-gap: 4px; }
  small { font-size: 16px; font-weight: 400; white-space: nowrap; }
  @container (max-width: 165px) { small { font-size: 12px; } }
  .aggregate { padding: 12px 16px; border-radius: 6px; background: var(--color-bg-secondary); }
  .aggregate-label { font-size: 16px; font-weight: 500; line-height: 24px; }
  .aggregate-label span { font-weight: 400; }
  .detail .aggregate { padding: 16px; }
  .detail .metrics { margin-top: 16px; }
  .detail .metric { border-color: transparent; }
  .history-table { max-height: 300px; overflow: auto; margin-top: 8px; padding: 16px 24px; border-radius: 6px; background: var(--color-bg-secondary); scrollbar-color: var(--color-border-strong) var(--color-bg-primary); scrollbar-width: thin; }
  table { width: 100%; min-width: 943px; table-layout: fixed; border-collapse: collapse; text-align: left; font-size: 14px; line-height: 24px; }
  th { font-weight: 700; padding: 0 16px 4px 0; white-space: nowrap; }
  td { padding: 1px 16px 1px 0; white-space: nowrap; }
  td a:hover { text-decoration: underline; }
  .empty { white-space: normal; padding-top: 12px; }
  .availability { margin-top: 10px; color: var(--color-fg-gray); font-size: 12px; line-height: 18px; }
  .fce-breakdown { margin-top: 16px; font-size: 14px; line-height: 24px; }
  .fce-breakdown summary { width: fit-content; cursor: pointer; }
  .fce-breakdown dl { display: grid; grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); gap: 12px 24px; margin-top: 12px; }
  .fce-breakdown dl div { display: flex; justify-content: space-between; gap: 12px; }
  dt { color: var(--color-fg-gray); } dd { white-space: nowrap; }
  .history-message { margin-top: 8px; padding: 24px; border-radius: 6px; background: var(--color-bg-secondary); font-size: 14px; }
  button { text-decoration: underline; cursor: pointer; }
  a:focus-visible, button:focus-visible, .history-table:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; border-radius: 3px; }
  @media (max-width: 1100px) { .card-heading { grid-template-columns: 1fr; gap: 16px; } }
  @media (max-width: 760px) { article { padding: 20px; } .metrics { gap: 8px; } .metric { padding: 6px 8px; font-size: 13px; line-height: 20px; } small { font-size: 12px; } .history-table { padding: 12px; } .aggregate-label { font-size: 14px; } }
  @media (max-width: 360px) { .metrics { grid-template-columns: 1fr; } }
</style>
