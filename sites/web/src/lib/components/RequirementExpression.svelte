<script lang="ts">
  import type { Requirement } from '$lib/course-requirements';
  let { node, root = false, inline = false, links = true }: { node: Requirement; root?: boolean; inline?: boolean; links?: boolean } = $props();
</script>

{#snippet expression(item: Requirement, top = false)}
  {#if item.kind === 'course'}
    {#if links}
      <a class="course-chip" data-sveltekit-reload href={`/?q=${encodeURIComponent(item.code)}`} title={item.grade ? `Minimum grade ${item.grade} required` : undefined}>{item.code}</a>
    {:else}<span class="summary-code">{item.code}</span>{/if}
  {:else if item.kind === 'text'}<span class="condition">{item.text}</span>
  {:else}
    <span class="expression-group" class:inline class:group-rows={top && item.operator === 'all' && !inline}>
      {#if item.operator === 'any' && item.count > 1}<span class="condition">At least {item.count} of</span>{/if}
      {#if !top}<span class="parenthesis">(</span>{/if}
      {#each item.children as child, index}
        <span class="expression-part">{@render expression(child)}{#if index < item.children.length - 1}<span class="operator">{item.operator === 'any' ? 'or' : 'and'}</span>{/if}</span>
      {/each}
      {#if !top}<span class="parenthesis">)</span>{/if}
    </span>
  {/if}
{/snippet}

{@render expression(node, root)}

<style>
  .expression-group, .expression-part { display: inline-flex; flex-wrap: wrap; align-items: center; gap: 6px; }
  .expression-group.group-rows { display: flex; flex-direction: column; align-items: start; gap: 7px; }
  .group-rows > .expression-part { display: flex; }
  .course-chip { display: inline-flex; align-items: center; gap: 6px; padding: 3px 8px; border-radius: 4px; background: var(--color-bg-secondary); color: var(--color-fg-black); font-size: 12px; line-height: 20px; white-space: nowrap; text-decoration: none; }
  .course-chip:hover { outline: 1px solid var(--color-fg-light-gray); }
  .course-chip:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 2px; }
  .operator, .parenthesis, .condition { font-size: 13px; line-height: 24px; }
  .inline, .inline .expression-part { gap: 3px; }
  .inline .operator, .inline .parenthesis, .inline .condition { font-size: inherit; line-height: inherit; }
  .summary-code { font-weight: 500; white-space: nowrap; }
  .operator { margin: 0 2px; }
  .parenthesis { padding: 0 2px; }
</style>
