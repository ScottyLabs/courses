<script lang="ts">
  import DesignIcon from './DesignIcon.svelte';
  let { code, label, value }: { code: string; label: 'Prerequisites' | 'Corequisites'; value: string } = $props();
  let open = $state(false);
  let hovered = $state(false);
  const shown = $derived(open || hovered);
  let container = $state<HTMLDivElement>();
  const empty = $derived(!value.trim() || /^none[.!]?$/i.test(value.trim()));
  const parts = $derived(value.split(/(\b\d{2}-\d{3}\b)/));
  const popupId = $derived(`requirements-${label.toLowerCase()}-${code}`);
  const concise = $derived(value.length <= 24 && !/[()]/.test(value));

  function closeOnBlur(event: FocusEvent) {
    if (!(event.relatedTarget instanceof Node) || !container?.contains(event.relatedTarget)) open = false;
  }
</script>

<svelte:window onclick={event => { if (event.target instanceof Node && !container?.contains(event.target)) { open = false; hovered = false; } }} onkeydown={event => { if (event.key === 'Escape') { open = false; hovered = false; } }} />

<div class="requirement" role="group" aria-label={`${label} for ${code}`} bind:this={container} onpointerenter={event => { if (event.pointerType === 'mouse' && !empty) hovered = true; }} onpointerleave={() => hovered = false} onfocusout={closeOnBlur}>
  <strong>{label}:</strong>
  {#if empty}<span>None</span>
  {:else}
    <button class="requirement-trigger" aria-expanded={shown} aria-controls={popupId} onclick={() => open = !open}>
      {concise ? value : 'View requirements'}<DesignIcon name="chevron-down" size={14} />
    </button>
    {#if shown}
      <div id={popupId} class="requirement-popover" role="region" aria-label={`${label} for ${code}`}>
        <p>{#each parts as part}{#if /^\d{2}-\d{3}$/.test(part)}<a class="course-chip" data-sveltekit-reload href={`/?q=${encodeURIComponent(part)}`}>{part}</a>{:else}{part}{/if}{/each}</p>
      </div>
    {/if}
  {/if}
</div>

<style>
  .requirement { position: relative; display: inline-flex; align-items: baseline; gap: 8px; min-width: 0; }
  strong { font-weight: 600; white-space: nowrap; }
  .requirement-trigger { display: inline-flex; align-items: center; gap: 4px; color: var(--color-fg-black); cursor: pointer; text-align: left; }
  .requirement-trigger:hover { color: var(--color-brand); }
  .requirement-popover { position: absolute; top: calc(100% + 8px); left: 0; z-index: 12; width: max-content; max-width: min(380px, calc(100vw - 64px)); padding: 12px 14px; border: 1px solid var(--color-border); border-radius: 7px; background: var(--color-bg-primary); box-shadow: 0 3px 12px #0000001a; font-size: 12px; font-weight: 400; line-height: 30px; overflow-wrap: anywhere; }
  .requirement-popover::before { position: absolute; top: -10px; right: 0; left: 0; height: 10px; content: ''; }
  .requirement-popover p { margin: 0; white-space: pre-wrap; }
  .course-chip { display: inline-block; padding: 1px 7px; border-radius: 3px; background: var(--color-bg-secondary); color: var(--color-fg-black); font-size: 11px; line-height: 20px; text-decoration: none; }
  .course-chip:hover { color: var(--color-brand); text-decoration: underline; }
  a:focus-visible, button:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (pointer: coarse) { .requirement-trigger { min-height: 36px; } }
</style>
