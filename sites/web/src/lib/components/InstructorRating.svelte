<script lang="ts">
  import { Star } from '@lucide/svelte';
  let { value }: { value: number | null | undefined } = $props();
</script>
{#if value !== null && value !== undefined}
  <span class="rating" aria-label={`${value.toFixed(2)} out of 5`}>
    <span class="stars" aria-hidden="true">{#each [0, 1, 2, 3, 4] as index}<span class="star"><Star size={19} fill="currentColor" strokeWidth={0} /><span class="fill" style:clip-path={`inset(0 ${100 - Math.max(0, Math.min(1, value - index)) * 100}% 0 0)`}><Star size={19} fill="currentColor" strokeWidth={0} /></span></span>{/each}</span>
    <span>{value.toFixed(2)}</span>
  </span>
{:else}<span aria-label="Not available">&mdash;</span>{/if}
<style>
  .rating { display: inline-flex; align-items: center; gap: 4px; }
  .stars { display: inline-flex; gap: 2px; }
  .star { display: inline-flex; position: relative; width: 19px; height: 19px; color: var(--color-fg-light-gray); }
  .fill { position: absolute; inset: 0; color: var(--color-fg-gray); }
  @container (max-width: 165px) { .stars { display: none; } }
  @media (max-width: 760px) { .stars { display: none; } }
</style>
