<script lang="ts">
  import { evaluate, type AuditNode } from '$lib/program-audit';
  import { personal } from '$lib/profile';
  import { canAccessMemberData } from '$lib/session';
  import { checkGoals, type Entry, type DegreePlan, type Progress } from '$lib/degree-plan';

  type Program = { id: string; name: string; audit_name: string | null };
  let { plan, entries, busy, change, add }: {
    plan: DegreePlan;
    entries: Entry[];
    busy: boolean;
    change: (patch: Partial<DegreePlan>) => Promise<void>;
    add: (code: string) => void;
  } = $props();
  let options = $state<Program[]>([]);
  let trees = $state.raw<Record<string, AuditNode>>({});
  let issues = $state<string[]>([]);
  let retry = $state(0);
  let program = $state('');
  let label = $state('');
  let codes = $state('');
  let count = $state(1);
  let error = $state('');
  let completedOnly = $state(false);
  const matches = $derived(new Map(entries.map(entry => [entry.code, entry.status])));
  const selected = $derived(plan.programs.join(','));
  const included = $derived(entries.filter(entry => !completedOnly || entry.status === 'taken'));
  const goals = $derived(checkGoals(plan.goals, included));
  const audits = $derived(plan.programs.map(id => ({
    id, title: options.find(item => item.id === id)?.name || id,
    result: trees[id] ? evaluate(trees[id], included) : null,
  })));

  $effect(() => {
    retry;
    if (!$canAccessMemberData) return;
    const controller = new AbortController();
    void personal<{items: Program[]}>('/api/programs', {signal: controller.signal})
      .then(data => { if (!controller.signal.aborted) { options = data.items; error = ''; } })
      .catch(() => { if (!controller.signal.aborted) error = 'Requirement lists could not load.'; });
    return () => controller.abort();
  });

  $effect(() => {
    retry;
    const controller = new AbortController();
    const signal = controller.signal;
    issues = [];
    trees = {};
    if (!$canAccessMemberData || !selected) return;
    for (const id of selected.split(',')) {
      void personal<{tree: AuditNode}>(`/api/programs/${encodeURIComponent(id)}`, {signal})
        .then(data => {
          if (!data.tree) throw new Error('Missing requirements');
          if (!signal.aborted) trees = {...trees, [id]: data.tree};
        })
        .catch(() => { if (!signal.aborted) issues.push(id); });
    }
    return () => controller.abort();
  });

  const optionsList = $derived([...new Set(codes.trim().split(/[,\s]+/u).filter(Boolean))]);
  const valid = $derived(label.trim() && count > 0 && count <= optionsList.length && optionsList.every(code => /^\d{2}-\d{3}$/u.test(code)));
  async function addGoal(event: SubmitEvent) {
    event.preventDefault();
    if (!valid) return;
    const previous = plan.revision;
    await change({goals: [...plan.goals, {label: label.trim(), codes: optionsList, count}]});
    if (plan.revision === previous) return;
    label = ''; codes = ''; count = 1;
  }
</script>

{#snippet requirement(item: Progress)}
  <details class="rule">
    <summary>
      <span>{item.label}</span>
      <small class:covered={item.status === 'Covered'}>{item.status} {#if item.needed > 0}· {Math.min(item.matched,item.needed)}/{item.needed}{/if}</small>
    </summary>
    <div class="nested">
      {#if item.minimum}<p>{item.units} / {item.minimum} units</p>{/if}
      {#each item.review as rule}<p>{rule}</p>{/each}
      {#if item.children.length}
        {#each item.children as child}{@render requirement(child)}{/each}
      {:else}
        <div class="codes">
          {#each item.codes as code}
            {@const match = matches.get(code)}
            {#if match}<span>{code} · {match}</span>
            {:else}<button disabled={busy} onclick={() => add(code)}>+ {code}</button>{/if}
          {/each}
        </div>
      {/if}
    </div>
  </details>
{/snippet}

<section aria-label="Degree requirements">
  <h2>Degree requirements</h2>
  <label>Count toward requirements
    <select bind:value={completedOnly}><option value={false}>Completed, current & planned</option><option value={true}>Completed only</option></select>
  </label>
  {#if error}<p role="alert">{error} <button onclick={() => retry++}>Retry</button></p>
  {:else if options.length}
    <label>Catalog requirements
      <select bind:value={program} disabled={busy}>
        <option value="">Choose a program or entry year</option>
        {#each options as item}
          <option value={item.id} disabled={plan.programs.includes(item.id)}>{item.name}{item.audit_name ? ` · ${item.audit_name}` : ''} ({item.id})</option>
        {/each}
      </select>
    </label>
    <button disabled={busy || !program || plan.programs.includes(program) || plan.programs.length >= 10}
      onclick={() => { change({programs: [...plan.programs, program]}); program = ''; }}>Add requirements</button>
  {:else}
    <p>{!$canAccessMemberData ? 'CMU catalog access is required for program lists.' : 'Use custom requirements if your program is missing.'}</p>
  {/if}
  {#each audits as audit (audit.id)}
    <div class="group">
      <div class="line"><strong>{audit.title}</strong>
        <button disabled={busy} aria-label={`Remove ${audit.title}`} onclick={() => change({ programs: plan.programs.filter(id => id !== audit.id) })}>Remove</button>
      </div>
      {#if audit.result}
        {#if audit.result.children.length}
          {@const children = audit.result.children}
          <p>{children.filter(child => child.status === 'Open').length} open · {children.filter(child => child.status === 'Review').length} to review across all options</p>
        {/if}
        {@render requirement(audit.result)}
      {:else if issues.includes(audit.id) || !$canAccessMemberData}<p role="alert">Requirement details unavailable. <button onclick={() => retry++}>Retry</button></p>
      {:else}<p role="status">Checking requirements...</p>{/if}
    </div>
  {/each}
  <div class="group">
    <h3>My requirements</h3>
    <label>Degree unit target
      <input type="number" min="0" max="2000" placeholder="Set a target" value={plan.units || ''}
        disabled={busy} onchange={event => {
          const input = event.currentTarget;
          if (input.checkValidity()) change({units: Number(input.value)});
          else input.value = String(plan.units || '');
        }} />
    </label>
    {#each goals as goal, index}
      {@render requirement(goal)}
      <button class="remove" disabled={busy} onclick={() => change({goals: plan.goals.filter((_, i) => i !== index)})}>Remove {goal.label}</button>
    {/each}
    <details class="new">
      <summary>+ Add a course requirement</summary>
      <form onsubmit={addGoal}>
        <label>Requirement name<input required maxlength="60" placeholder="Math core" bind:value={label} /></label>
        <label>Eligible course codes<input required bind:value={codes} placeholder="21-120, 21-122" /></label>
        <label>Courses required<input type="number" min="1" max={Math.max(1,optionsList.length)} required bind:value={count} /></label>
        <button disabled={!valid || busy}>Add requirement</button>
      </form>
    </details>
  </div>
  <p>Coverage estimates use each course code once toward total units. Check grades, substitutions, double counting and any missing requirements in Stellic.</p>
</section>

<style>
  section { min-width: 0; overflow-wrap: anywhere; font-size: 14px; }
  h3, strong { font-size: 14px; font-weight: 600; }
  p { margin-top: 10px; white-space: pre-line; font-size: 13px; line-height: 1.5; color: var(--color-fg-gray); }
  label { margin: 14px 0 10px; }
  .line, summary, .codes { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
  summary { cursor: pointer; padding: 10px 0; list-style: none; }
  summary::before { content: '›'; font-weight: 600; }
  details[open] > summary::before { transform: rotate(90deg); }
  summary span { flex: 1; }
  summary:focus-visible { outline: 2px solid var(--color-brand); }
  .group, .rule { margin-top: 12px; border-top: 1px solid var(--color-border); }
  .group { padding-top: 16px; }
  .nested { padding-left: 12px; border-left: 2px solid var(--color-border); }
  .nested .rule { margin: 0; }
  .codes { flex-wrap: wrap; justify-content: start; font-size: 12px; }
  .codes button, .line button, .remove { min-height: 30px; padding: 4px 8px; font-size: 12px; }
  .new { color: var(--color-brand); margin-top: 12px; }
  form { color: var(--color-fg-black); }
  small { font-size: 12px; color: var(--color-fg-gray); }
  .covered { color: var(--color-brand); font-weight: 600; }
</style>
