<script lang="ts">
  import { CircleHelp } from '@lucide/svelte';
  import { parseRequirements } from '$lib/course-requirements';
  import RequirementExpression from './RequirementExpression.svelte';

  let { code, label, value, tree = null }: {
    code: string; label: 'Prerequisites' | 'Corequisites'; value: string;
    tree?: unknown;
  } = $props();
  let open = $state(false);
  let hovered = $state(false);
  const shown = $derived(open || hovered);
  let container = $state<HTMLDivElement>();
  const requirement = $derived(parseRequirements(tree, value));
  const popupId = $derived(`requirements-${label.toLowerCase()}-${code}`);

  function closeOnBlur(event: FocusEvent) {
    if (!(event.relatedTarget instanceof Node) || !container?.contains(event.relatedTarget)) open = false;
  }
</script>

<svelte:window onclick={event => { if (event.target instanceof Node && !container?.contains(event.target)) { open = false; hovered = false; } }} onkeydown={event => { if (event.key === 'Escape') { open = false; hovered = false; } }} />

<div class="requirement" role="group" aria-label={`${label} for ${code}`} bind:this={container} onpointerenter={event => { if (event.pointerType === 'mouse' && requirement) hovered = true; }} onpointerleave={() => hovered = false} onfocusout={closeOnBlur}>
  <strong>{label}:</strong>
  {#if !requirement}<span>None</span>
  {:else}
    <button class="requirement-trigger" aria-expanded={shown} aria-controls={popupId} onclick={() => open = !open}>
      <RequirementExpression node={requirement} root inline links={false} />
    </button>
    <span class="fulfillment-check" role="img" aria-label="Prerequisite fulfillment unknown" title="Completed-course history has not been checked"><CircleHelp size={14} strokeWidth={1.7} /></span>
    {#if shown}
      <div id={popupId} class="requirement-popover" role="region" aria-label={`${label} for ${code}`}>
        <RequirementExpression node={requirement} root />
        {#if tree}<details class="full-text"><summary>Full requirement text</summary><p>{value}</p></details>{/if}
      </div>
    {/if}
  {/if}
</div>

<style>
  .requirement { position: relative; display: inline-flex; align-items: baseline; gap: 6px; min-width: 0; max-width: 100%; }
  strong { font-weight: 600; white-space: nowrap; }
  .requirement-trigger { display: inline-flex; align-items: center; gap: 4px; min-width: 0; line-height: inherit; color: var(--color-fg-black); cursor: pointer; text-align: left; }
  .requirement-trigger:hover { color: var(--color-brand); }
  .fulfillment-check { display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; width: 16px; height: 16px; color: var(--color-fg-light-gray); opacity: .65; }
  .requirement-popover { position: absolute; top: calc(100% + 8px); left: 0; z-index: 12; width: max-content; max-width: min(480px, calc(100vw - 64px)); padding: 12px 14px; border: 1px solid var(--color-border); border-radius: 10px; background: var(--color-bg-primary); box-shadow: 0 3px 12px #0000001a; font-size: 12px; font-weight: 400; line-height: 24px; overflow-wrap: anywhere; }
  .requirement-popover::before { position: absolute; top: -10px; right: 0; left: 0; height: 10px; content: ''; }
  .full-text { margin-top: 8px; max-width: 400px; color: var(--color-fg-gray); font-size: 11px; line-height: 18px; }
  .full-text summary { width: fit-content; cursor: pointer; }
  .full-text p { margin-top: 6px; }
  button:focus-visible, summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (pointer: coarse) { .requirement-trigger { min-height: 36px; } }
</style>
