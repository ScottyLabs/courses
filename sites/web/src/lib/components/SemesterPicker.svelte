<script lang="ts">
  import { termLabel } from '$lib/course-offerings';
  import DesignIcon from './DesignIcon.svelte';
  let { code, terms, selected, onchange }: {
    code: string; terms: string[]; selected: string[]; onchange: (terms: string[]) => void;
  } = $props();
  let menu = $state<HTMLDetailsElement>();
  let menuOpen = $state(false);
  const label = $derived(selected.length > 1 ? `${selected.length} semesters` : selected[0] ? termLabel(selected[0]) : 'Select semesters');
  function toggle(term: string, checked: boolean) {
    onchange(terms.filter(value => value === term ? checked : selected.includes(value)));
  }
</script>

<svelte:window onclick={event => { if (event.target instanceof Node && !menu?.contains(event.target)) menuOpen = false; }} onkeydown={event => { if (event.key === 'Escape') menuOpen = false; }} />

<div class="semester-picker">
  <DesignIcon name="calendar" size={20} />
  <details bind:this={menu} bind:open={menuOpen}>
    <summary aria-label={`Semesters for ${code}`}>{terms.length ? label : 'No offerings listed'}<DesignIcon name="chevron-down" size={16} /></summary>
    <div class="semester-menu" role="group" aria-label={`Choose semesters for ${code}`}>
      {#each terms as term, index}
        <label><input type="checkbox" checked={selected.includes(term)} onchange={event => toggle(term, event.currentTarget.checked)} /><span>{termLabel(term)}{#if index === 0}<small>Latest offering</small>{/if}</span></label>
      {:else}<p>No offerings listed</p>{/each}
    </div>
  </details>
</div>

<style>
  .semester-picker { display: flex; align-items: center; gap: 8px; }
  details { position: relative; }
  summary { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-width: 126px; min-height: 28px; padding: 2px 8px; border: 1px solid var(--color-fg-light-gray); border-radius: 3px; font-size: 12px; line-height: 20px; list-style: none; cursor: pointer; }
  summary::-webkit-details-marker { display: none; }
  .semester-menu { position: absolute; z-index: 10; top: calc(100% + 4px); right: 0; min-width: 200px; max-height: 224px; overflow-y: auto; padding: 4px; border: 1px solid var(--color-border); border-radius: 5px; background: var(--color-bg-primary); box-shadow: 0 4px 12px #00000014; }
  label { display: flex; align-items: center; gap: 8px; padding: 6px 8px; font-size: 12px; cursor: pointer; }
  label:hover { background: var(--color-bg-secondary); }
  input { width: 14px; height: 14px; accent-color: var(--color-brand); }
  small { display: block; color: var(--color-fg-gray); font-size: 11px; line-height: 16px; }
  summary:focus-visible, input:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (pointer: coarse) { summary, label { min-height: 44px; } }
</style>
