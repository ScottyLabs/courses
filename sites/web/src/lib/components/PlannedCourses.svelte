<script lang="ts">
  import { personal } from '$lib/profile';
  import { queryCatalog } from '$lib/catalog-sqlite';
  import { shortTerm, type DegreePlan } from '$lib/degree-plan';
  import type { Schedule } from '$lib/schedules';
  import { termLabel } from '$lib/course-offerings';

  let { schedule, disabled, add }: {
    schedule: Schedule;
    disabled: boolean;
    add: (code: string) => void;
  } = $props();
  let open = $state(false);
  let courses = $state<string[]>([]);
  let offered = $state.raw(new Set<string>());
  let loading = $state(false);
  let error = $state('');
  let retry = $state(0);

  $effect(() => {
    const term = schedule.term_id;
    retry;
    if (!open) return;
    const controller = new AbortController();
    const signal = controller.signal;
    loading = true;
    error = '';
    void personal<DegreePlan | null>('/api/degree-plan', { signal })
      .then(async plan => {
        const selection = plan?.courses.filter(item => item.term === shortTerm(term)) ?? [];
        const rows = selection.length ? await queryCatalog(
          "SELECT code FROM catalog_courses WHERE term_id = ?", [term]
        ) : [];
        if (!signal.aborted) {
          courses = selection.map(item => item.code);
          offered = new Set(rows.flatMap(row =>
            typeof row === 'object' && row && 'code' in row && typeof row.code === 'string' ? [row.code] : []
          ));
        }
      })
      .catch(() => { if (!signal.aborted) error = 'Planned courses could not load.'; })
      .finally(() => { if (!signal.aborted) loading = false; });
    return () => controller.abort();
  });
</script>

<details bind:open>
  <summary>From my four-year plan</summary>
  {#if loading}<span role="status">Loading...</span>
  {:else if error}<span role="alert">{error} <button onclick={() => retry++}>Retry</button></span>
  {:else if !courses.length}<span>No planned courses for {termLabel(schedule.term_id)}.</span>
  {:else}
    {#each courses as code}
      {#if schedule.items.some(item => item.course_code === code)}<span>{code} · Added</span>
      {:else if !offered.has(code)}<span>{code} · No published offering</span>
      {:else}<button disabled={disabled || schedule.items.length >= 50} onclick={() => add(code)}>+ {code}</button>{/if}
    {/each}
  {/if}
</details>

<style>
  details { font-size: 13px; margin-top: 14px; color: var(--color-fg-gray); }
  summary { color: var(--color-brand); cursor: pointer; }
  span, button { display: inline-block; margin: 8px 12px 0 0; }
</style>
