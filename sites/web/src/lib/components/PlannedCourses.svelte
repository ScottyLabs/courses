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
  let plans = $state.raw<DegreePlan[]>([]);
  let selected = $state('');
  const plan = $derived(plans.find(item => item.id === selected) ?? plans[0]);
  const courses = $derived(plan?.courses
    .filter(item => item.term === shortTerm(schedule.term_id))
    .map(item => item.code) ?? []);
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
    void personal<DegreePlan[]>('/api/degree-plans', { signal })
      .then(async list => {
        const rows = list.some(item => item.courses.some(course => course.term === shortTerm(term)))
          ? await queryCatalog("SELECT code FROM catalog_courses WHERE term_id = ?", [term])
          : [];
        if (!signal.aborted) {
          plans = list;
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
  <summary>From my four-year plans</summary>
  {#if loading}<span role="status">Loading...</span>
  {:else if error}<span role="alert">{error} <button onclick={() => retry++}>Retry</button></span>
  {:else}
    {#if plan}
      <label>Plan
        <select value={plan.id} disabled={disabled} onchange={event => selected = event.currentTarget.value}>
          {#each plans as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
        </select>
      </label>
      <a href={`/schedules/degree?plan=${encodeURIComponent(plan.id)}`}>Open plan &rarr;</a>
    {/if}
    {#if !courses.length}<span>No planned courses for {termLabel(schedule.term_id)}.</span>
  {:else}
    {#each courses as code}
      {#if schedule.items.some(item => item.course_code === code)}<span>{code} · Added</span>
      {:else if !offered.has(code)}<span>{code} · No published offering</span>
      {:else}<button disabled={disabled || schedule.items.length >= 50} onclick={() => add(code)}>+ {code}</button>{/if}
    {/each}
    {/if}
  {/if}
</details>

<style>
  details { font-size: 13px; margin-top: 14px; color: var(--color-fg-gray); }
  label { display: flex; align-items: center; gap: 8px; margin: 10px 0 6px; }
  select { min-width: 0; max-width: 100%; padding: 6px; color: var(--color-fg-black); border: 1px solid var(--color-border-strong); background: var(--color-bg-primary); border-radius: 4px; }
  a { display: block; color: var(--color-brand); }
  summary { color: var(--color-brand); cursor: pointer; }
  span, button { display: inline-block; margin: 8px 12px 0 0; }
</style>
