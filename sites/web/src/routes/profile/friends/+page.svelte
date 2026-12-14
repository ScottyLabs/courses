<script lang="ts">
  import { page } from '$app/state';
  import { session } from '$lib/session';
  import { personal, jsonBody, type Friend } from '$lib/profile';
  import { User, BookOpen, Link, Plus, X } from '@lucide/svelte';
  import FriendPicker from '$lib/components/FriendPicker.svelte';
  import '$lib/profile.css';
  let friends = $state<Friend[]>([]);
  let sharing = $state(false);
  let settingsLoaded = $state(false);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state('');
  let message = $state('');
  let andrew = $state('');
  let shareLink = $state('');
  let loadFailed = $state(false);
  let revision = $state(0);
  let redeemed = $state('');
  const token = $derived(page.url.searchParams.get('invite') ?? '');
  $effect(() => {
    const target = page.url.searchParams.get('add')?.trim().toLowerCase() ?? '';
    if (/^[a-z0-9_-]{1,64}$/u.test(target)) andrew = target;
  });
  $effect(() => {
    if (!message) return;
    const timer = setTimeout(() => { message = ''; }, 4000);
    return () => clearTimeout(timer);
  });
  $effect(() => {
    const state = $session.status; revision;
    friends = []; sharing = false; settingsLoaded = false; loading = true; loadFailed = false; error = '';
    if (state !== 'signed-in') return;
    const controller = new AbortController();
    void Promise.all([
      personal<Friend[]>('/api/profile/friends', { signal: controller.signal }),
      personal<{ share_courses: boolean }>('/api/profile/friend-visibility', { signal: controller.signal })
    ]).then(([rows, settings]) => { if (!controller.signal.aborted) { friends = rows; sharing = settings.share_courses; settingsLoaded = true; } })
      .catch(issue => { if (!controller.signal.aborted) { loadFailed = true; error = issue.message; } })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    return () => controller.abort();
  });
  async function act(action: () => Promise<void>, success: string) {
    busy = true; error = ''; message = '';
    try { await action(); message = success; revision++; }
    catch (issue) { error = issue instanceof Error ? issue.message : 'The request failed. Please retry.'; }
    finally { busy = false; }
  }
  async function hideSchedule(friend: Friend, hidden: boolean) {
    if (busy) return;
    busy = true; error = ''; message = '';
    try {
      await personal(`/api/profile/friends/${encodeURIComponent(friend.id)}/schedule-visibility`, jsonBody('PUT', { hidden }));
      friends = friends.map(item => item.id === friend.id ? { ...item, schedule_hidden: hidden } : item);
    } catch (issue) { error = issue instanceof Error ? issue.message : 'Schedule visibility could not change.'; }
    finally { busy = false; }
  }
  function request(event: SubmitEvent) {
    event.preventDefault();
    if (!andrew) return;
    void act(async () => { await personal('/api/profile/friends', jsonBody('POST', { andrew_id: andrew })); andrew = ''; }, 'Friend request sent.');
  }
  async function showLink() {
    busy = true; error = ''; message = '';
    try { shareLink = (await personal<{ url: string }>('/api/profile/friend-link')).url; }
    catch (issue) { error = issue instanceof Error ? issue.message : 'The link could not be loaded.'; }
    finally { busy = false; }
  }
  async function copyLink() {
    error = ''; message = '';
    try { await navigator.clipboard.writeText(shareLink); message = 'Link copied.'; }
    catch { error = 'Could not copy. Select and copy the link instead.'; }
  }
  function redeem() {
    void act(async () => { await personal(`/api/profile/friend-invites/${encodeURIComponent(token)}/redeem`, { method: 'POST' }); redeemed = token; }, 'Invitation accepted. You are now friends.');
  }
</script>
<svelte:head><title>Friends · CMU Courses</title></svelte:head>
<section class="profile-page" aria-busy={loading || busy}>
  {#if error || message}
    <aside class="friend-notice" role={error ? 'alert' : 'status'}>
      <p>{error || message}</p>
      {#if error && loadFailed}<button disabled={busy || loading} onclick={() => revision++}>Retry</button>{/if}
      <button class="dismiss-notice" aria-label="Dismiss notification" onclick={() => { error = ''; message = ''; }}><X size={16} /></button>
    </aside>
  {/if}
  <header class="profile-header">
    <div class="friends-heading">
      <h1>Friends</h1>
      <button disabled={busy || loading} onclick={() => revision++}>Refresh friends and sharing</button>
    </div>
    <form class="profile-controls" onsubmit={request}>
      <FriendPicker bind:value={andrew} {revision} disabled={busy || loading} />
      <button disabled={busy || loading || !andrew}><Plus size={16} class="inline" /> Add Friend</button>
      <button type="button" disabled={busy || loading} onclick={showLink}><Link size={16} class="inline" /> Share Link</button>
    </form>
    {#if shareLink}
      <div class="share-link-controls">
        <label>Friend link<input readonly value={shareLink} onfocus={event => event.currentTarget.select()} /></label>
        <button type="button" onclick={copyLink}>Copy link</button>
      </div>
    {/if}
    {#if token && redeemed !== token}<div class="profile-message"><h2>Friend invitation</h2><p>Accept this invitation to become friends with its sender. Course sharing remains a separate choice.</p><button disabled={busy} onclick={redeem}>Accept invitation</button></div>{/if}
    <label class="sharing"><input type="checkbox" checked={sharing} disabled={busy || loading || !settingsLoaded} onchange={event => { const checked = event.currentTarget.checked; event.currentTarget.checked = sharing; void act(async () => { await personal('/api/profile/friend-visibility', jsonBody('PUT', { share_courses: checked })); }, ''); }} /> Share courses in common with friends</label>
  </header>
  <div class="profile-content">

    {#if loading}<p class="profile-placeholder" role="status">Loading friends...</p>{:else if !loadFailed && !friends.length}<p class="profile-placeholder">No friends or requests yet. Add a friend or share an invitation to get started.</p>{/if}
    {#each ['incoming', 'outgoing', 'accepted'] as group}
      {@const rows = friends.filter(friend => friend.status === group)}
      {#if rows.length}<h2 class="group-title">{group === 'incoming' ? 'Incoming requests' : group === 'outgoing' ? 'Outgoing requests' : 'Your friends'}</h2>
        <div class="profile-grid friend-grid">
          {#each rows as friend (friend.id)}<article class="profile-card friend-card">
            <div class="friend-identity"><span class="avatar"><User size={28} /></span><h3>{friend.name}</h3></div>
            {#if group === 'accepted'}<p><BookOpen size={18} class="inline" /> Shared courses</p>
              {#if friend.shared_courses.length}<div class="shared">{#each friend.shared_courses as code}<a href={`/courses/${encodeURIComponent(code)}`}>{code}</a>{/each}</div>{:else}<p class="profile-placeholder">No shared courses.</p>{/if}
            {/if}
            {#if group === 'accepted'}<label class="sharing friend-schedule-setting"><input type="checkbox" checked={friend.schedule_hidden ?? false} disabled={busy} aria-label={`Hide my schedule from ${friend.name}`} onchange={event => { const checked = event.currentTarget.checked; event.currentTarget.checked = friend.schedule_hidden ?? false; void hideSchedule(friend, checked); }} /> Hide my schedule</label>{/if}
            <div class="profile-controls">
              {#if group === 'incoming'}<button disabled={busy} onclick={() => act(async () => { await personal(`/api/profile/friends/${encodeURIComponent(friend.id)}/accept`, { method: 'POST' }); }, 'Friend request accepted.')}>Accept</button>{/if}
              <button disabled={busy} onclick={() => act(async () => { await personal(`/api/profile/friends/${encodeURIComponent(friend.id)}`, { method: 'DELETE' }); }, group === 'accepted' ? 'Friend removed.' : 'Request removed.')}>{group === 'incoming' ? 'Decline' : group === 'outgoing' ? 'Cancel request' : 'Remove friend'}</button>
            </div>
          </article>{/each}
        </div>
      {/if}
    {/each}
  </div>
</section>
<style>
  .friend-notice { position: fixed; top: 24px; right: 24px; z-index: 60; display: flex; align-items: center; gap: 12px; max-width: min(400px, calc(100vw - 32px)); padding: 12px 16px; border: 1px solid var(--color-border-strong); border-radius: 8px; background: var(--color-bg-primary); box-shadow: 0 4px 16px #0002; font-size: 14px; }
  .friend-notice p { min-width: 0; overflow-wrap: anywhere; }
  .friend-notice .dismiss-notice { display: grid; place-items: center; flex-shrink: 0; min-height: 32px; padding: 4px; border: 0; border-radius: 4px; }
  .share-link-controls { display: flex; flex-wrap: wrap; align-items: end; gap: 12px; margin-top: 16px; }
  .share-link-controls label { flex: 1; min-width: min(100%, 260px); }
  .friends-heading { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
  .sharing { flex-direction: row; align-items: center; gap: 10px; margin-top: 20px; }
  .friend-schedule-setting { font-size: 13px; margin-top: 12px; }
  .group-title { margin: 20px 0 12px; }
  .friend-card { padding: 20px; }
  .friend-identity { display: flex; align-items: center; gap: 12px; margin-bottom: 20px; }
  .avatar { display: flex; align-items: center; justify-content: center; width: 48px; height: 48px; border-radius: 50%; background: var(--color-bg-secondary); color: var(--color-fg-gray); }
  .shared { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
  .shared a { padding: 3px 8px; background: var(--color-bg-secondary); border-radius: 3px; font-size: 12px; }
</style>
