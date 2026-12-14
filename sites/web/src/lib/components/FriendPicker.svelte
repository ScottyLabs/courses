<script lang="ts">
  import { untrack } from 'svelte';
  import { searchFriends, type FriendMatch } from '$lib/friend-search';
  let { value = $bindable(''), disabled = false, revision = 0 }: { value?: string; disabled?: boolean; revision?: number } = $props();
  const id = $props.id();
  let query = $state('');
  let matches = $state<FriendMatch[]>([]);
  let loading = $state(false);
  let error = $state('');
  let open = $state(false);
  let active = $state(0);
  let retry = $state(0);
  const expanded = $derived(open && query.trim().length >= 2 && !value && !disabled);
  $effect(() => {
    const selected = value;
    untrack(() => { if (selected || !open) query = selected; });
  });
  $effect(() => {
    const text = query.trim();
    revision; retry;
    matches = []; error = ''; active = 0; loading = false;
    if (disabled || value || text.length < 2) return;
    const controller = new AbortController();
    loading = true;
    const timer = setTimeout(() => {
      void searchFriends(text, controller.signal)
        .then(rows => { if (!controller.signal.aborted) matches = rows; })
        .catch(issue => { if (!controller.signal.aborted) error = issue instanceof Error ? issue.message : 'Friend search failed.'; })
        .finally(() => { if (!controller.signal.aborted) loading = false; });
    }, 200);
    return () => { clearTimeout(timer); controller.abort(); };
  });
  function choose(match: FriendMatch) {
    if (match.status) return;
    value = match.andrew_id; query = match.andrew_id; open = false;
  }
  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') { open = false; return; }
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!open) { open = true; active = event.key === 'ArrowDown' ? 0 : Math.max(0, matches.length - 1); }
      else active = (active + (event.key === 'ArrowDown' ? 1 : -1) + Math.max(1, matches.length)) % Math.max(1, matches.length);
      document.getElementById(`${id}-option-${active}`)?.scrollIntoView({ block: 'nearest' });
    } else if (event.key === 'Enter' && expanded) {
      event.preventDefault();
      if (!loading && !error && matches[active]) choose(matches[active]);
    }
  }
  function relationship(status: FriendMatch['status']) {
    return status === 'accepted' ? 'Already friends' : status === 'incoming' ? 'Incoming request' : 'Request sent';
  }
</script>
<div class="friend-picker" onfocusout={event => { if (!event.currentTarget.contains(event.relatedTarget as Node | null)) open = false; }}>
  <label for={id}>Name or Andrew ID</label>
  <input id={id} role="combobox" aria-autocomplete="list" aria-expanded={expanded} aria-controls={`${id}-results`}
    aria-activedescendant={expanded && matches[active] ? `${id}-option-${active}` : undefined}
    autocomplete="off" placeholder="Search for a friend" maxlength="80" {disabled} required bind:value={query}
    oninput={() => { value = ''; open = true; active = 0; }} onfocus={() => open = true} onkeydown={keydown} />
  {#if expanded}<div class="friend-results">
    {#if loading}<p role="status">Searching...</p>
    {:else if error}<div role="alert"><p>{error}</p><button type="button" onclick={() => retry++}>Retry search</button></div>
    {:else if !matches.length}<p role="status">No matching users.</p>{/if}
    <ul id={`${id}-results`} role="listbox" aria-label="Matching people">
      {#each matches as match, index (match.andrew_id)}
        <li id={`${id}-option-${index}`} role="option" aria-selected={active === index} aria-disabled={Boolean(match.status)}>
          <button type="button" tabindex="-1" disabled={Boolean(match.status)} class:active={active === index}
            onpointerdown={event => event.preventDefault()} onclick={() => choose(match)}>
            <span>{match.name}</span><small>{match.andrew_id}{#if match.status}<span class="relationship">{relationship(match.status)}</span>{/if}</small>
          </button>
        </li>
      {/each}
    </ul>
  </div>{/if}
</div>
<style>
  .friend-picker { position: relative; width: min(100%, 400px); min-width: 0; }
  label { margin-bottom: 5px; }
  input { width: 100%; }
  .friend-results { position: absolute; z-index: 20; top: calc(100% + 4px); left: 0; width: 100%; max-height: 320px; overflow-y: auto; padding: 4px; border: 1px solid var(--color-border-strong); border-radius: 6px; background: var(--color-bg-primary); box-shadow: 0 6px 16px #0002; }
  ul { margin: 0; padding: 0; list-style: none; }
  .friend-results button { width: 100%; min-height: 44px; padding: 8px 10px; border: 0; border-radius: 4px; text-align: left; }
  .friend-results button.active, .friend-results button:hover { background: var(--color-bg-secondary); }
  .friend-results button:disabled { cursor: default; opacity: .7; }
  span { display: block; overflow-wrap: anywhere; font-size: 14px; line-height: 20px; }
  small { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 4px 12px; margin-top: 2px; color: var(--color-fg-gray); font-size: 12px; }
  .relationship { font-size: 12px; }
  p { margin: 8px; color: var(--color-fg-gray); font-size: 13px; }
</style>
