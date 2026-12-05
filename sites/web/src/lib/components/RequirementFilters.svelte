<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import type { FilterChoices } from '$lib/search';
  import { collegeLabel } from '$lib/gened-labels';
  import { termLabel } from '$lib/course-offerings';
  import { navigableRequirements, programRequirements, requirementCohorts, requirementGroups } from '$lib/gened-navigation';
  let { choices, selectedId, onselect, resetRevision = 0 }: { choices: FilterChoices['geneds']; selectedId: string; onselect: (id: string) => void; resetRevision?: number } = $props();
  let college = $state('');
  let program = $state('');
  let cohort = $state('');
  let search = $state('');
  let showOlder = $state(false);
  let mounted = $state(false);
  let initialized = $state(false);
  const items = $derived(navigableRequirements(choices));
  const selected = $derived(items.find(item => item.id === selectedId));
  const selectedCollege = $derived(selected?.college || college);
  const colleges = $derived([...new Set(items.map(item => item.college))].toSorted((a,b) => collegeLabel(a).localeCompare(collegeLabel(b))));
  const programs = $derived([...new Set(items.filter(item => item.college === selectedCollege).flatMap(item => item.navigation.programs))].toSorted());
  const selectedProgram = $derived(selected && selected.navigation.programs.length && !selected.navigation.programs.includes(program) ? selected.navigation.programs[0] : programs.includes(program) ? program : '');
  const applicable = $derived(programRequirements(items, selectedCollege, selectedProgram));
  const cohorts = $derived(requirementCohorts(applicable));
  const selectedCohort = $derived(selected?.navigation.cohortKey || (cohorts.some(item => item.key === cohort) ? cohort : cohorts[0]?.key || ''));
  const visibleCohorts = $derived(cohorts.filter((item,index) => showOlder || index < 4 || item.key === selectedCohort));
  const requirements = $derived(applicable.filter(item => item.navigation.cohortKey === selectedCohort));
  const groups = $derived(requirementGroups(requirements, search));
  onMount(() => { mounted = true; });
  $effect(() => {
    if (!mounted || choices.length === 0 || initialized) return;
    untrack(() => {
      if (!resetRevision) {
      try {
        const saved: unknown = JSON.parse(localStorage.getItem('cmucourses-requirements') || 'null');
        if (typeof saved === 'object' && saved !== null && 'college' in saved && typeof saved.college === 'string' && 'program' in saved && typeof saved.program === 'string' && 'cohort' in saved && typeof saved.cohort === 'string') {
          college = saved.college; program = saved.program; cohort = saved.cohort;
        }
      } catch { /* Browsing requirements works without local storage. */ }
      }
    });
    initialized = true;
  });
  $effect(() => { if (resetRevision > 0) { college = ''; program = ''; cohort = ''; search = ''; showOlder = false; } });
  $effect(() => {
    if (!initialized || choices.length === 0) return;
    try { localStorage.setItem('cmucourses-requirements', JSON.stringify({college:selectedCollege,program:selectedProgram,cohort:selectedCohort})); } catch { /* Keep the current selection for this visit. */ }
  });
  function chooseCollege(value: string) { college = value; program = ''; cohort = ''; search = ''; showOlder = false; onselect(''); }
  function clearRequirement() { college = selectedCollege; program = selectedProgram; cohort = selectedCohort; onselect(''); }
  function chooseProgram(value: string) { college = selectedCollege; program = value; cohort = ''; search = ''; showOlder = false; onselect(''); }
</script>

<div class="requirements-picker">
  <label>College<select aria-label="GenEd college" value={selectedCollege} disabled={!choices.length} onchange={event => chooseCollege(event.currentTarget.value)}><option value="">Choose a college</option>{#each colleges as value}<option value={value}>{collegeLabel(value)}</option>{/each}</select></label>
  {#if !choices.length}<p class="hint">Requirements are currently unavailable.</p>{/if}
  {#if selectedCollege}
    {#if programs.length}<label>Degree or program<select aria-label="Requirement degree or program" value={selectedProgram} onchange={event => chooseProgram(event.currentTarget.value)}><option value="">Shared / general requirements</option>{#each programs as value}<option value={value}>{value}</option>{/each}</select></label>{/if}
    <label>Entry year or catalog<select aria-label="Requirement entry year or catalog" value={selectedCohort} onchange={event => { college = selectedCollege; program = selectedProgram; cohort = event.currentTarget.value; search = ''; onselect(''); }}>{#each visibleCohorts as item}<option value={item.key}>{item.label}</option>{/each}</select></label>
    {#if cohorts.length > 4}<button class="text-button" onclick={() => showOlder = !showOlder}>{showOlder ? 'Show recent lists' : `Show all ${cohorts.length} entry years and catalogs`}</button>{/if}
    <p class="hint">{selectedProgram ? 'Includes shared college requirements. ' : ''}Choose your entry year or catalog, then a requirement to filter courses.</p>
    <label>Requirement<input type="search" aria-label="Search degree requirements" placeholder="Search writing, science..." bind:value={search} /></label>
    <div class="requirement-list" role="group" aria-label="Available degree requirements">
      <button class="requirement all" class:chosen={!selectedId} aria-pressed={!selectedId} onclick={clearRequirement}>No requirement filter</button>
      {#each groups as group (group.heading)}
        <details open><summary>{group.heading}<span>{group.items.length}</span></summary>
          {#each group.items as item (item.id)}
            <button class="requirement" class:chosen={selectedId === item.id} aria-pressed={selectedId === item.id} title={item.name} onclick={() => { college = selectedCollege; program = selectedProgram; cohort = selectedCohort; onselect(item.id); }}><span>{item.navigation.requirementLabel}</span>{#if requirements.some(other => other.id !== item.id && other.navigation.requirementLabel === item.navigation.requirementLabel)}<small class="scope">{item.navigation.programs.join(', ') || 'Shared requirements'}</small>{/if}{#if item.navigation.requirementPath.length > 2}<small>{item.navigation.requirementPath.slice(1, -1).join(' / ')}</small>{/if}</button>
          {/each}
        </details>
      {:else}<p class="hint" role="status">No requirements match this search.</p>{/each}
    </div>
    {#if selected}
      <details class="official"><summary>Official requirement details</summary><p>{selected.name}</p>{#if selected.eligibilityTerm}<p>Approved-course list: {termLabel(selected.eligibilityTerm)}</p>{/if}</details>
      <button class="text-button" onclick={clearRequirement}>Clear requirement filter</button>
    {/if}
    <p class="hint">Approval may depend on your major, section, and term. Confirm the requirement in Stellic.</p>
  {/if}
</div>
<style>
  .requirements-picker { display: flex; flex-direction: column; gap: 10px; margin-top: 12px; min-width: 0; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; line-height: 18px; font-weight: 600; }
  select, input { width: 100%; min-width: 0; height: 36px; border: 1px solid var(--color-fg-light-gray); border-radius: 6px; padding: 6px 28px 6px 10px; background-color: var(--color-bg-primary); color: var(--color-fg-black); font-size: 13px; font-weight: 400; }
  .hint, .official p { color: var(--color-fg-gray); font-size: 12px; line-height: 18px; overflow-wrap: anywhere; }
  .requirement-list { max-height: 300px; overflow-y: auto; border: 1px solid var(--color-border); border-radius: 6px; padding: 4px; }
  summary { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px; font-size: 12px; line-height: 18px; font-weight: 600; cursor: pointer; }
  summary span { color: var(--color-fg-gray); font-weight: 400; }
  .requirement { display: block; width: 100%; border-radius: 4px; padding: 8px 10px; text-align: left; font-size: 13px; line-height: 19px; overflow-wrap: anywhere; cursor: pointer; }
  .requirement small { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; color: var(--color-fg-gray); font-size: 11px; line-height: 16px; margin-top: 2px; }
  .requirement:hover, .requirement.chosen { background: var(--color-bg-secondary); }
  .requirement.chosen { box-shadow: inset 3px 0 var(--color-brand); font-weight: 600; }
  .all { margin-bottom: 4px; }
  .official { border-top: 1px solid var(--color-border); padding-top: 4px; }
  .official summary { padding-left: 0; }
  .official p { margin-bottom: 8px; }
  .text-button { align-self: start; text-align: left; font-size: 12px; line-height: 18px; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  button:focus-visible, select:focus-visible, input:focus-visible, summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 2px; }
  @media(pointer:coarse) { select, input, .requirement, summary, .text-button { min-height: 44px; } }
</style>
