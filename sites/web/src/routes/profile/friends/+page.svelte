<script lang="ts">
  import { page } from '$app/state';
  import { session } from '$lib/session';
  import { personal, jsonBody, type Friend } from '$lib/profile';
  import { User, BookOpen, Link, Plus } from '@lucide/svelte';
  import '$lib/profile.css';
  let friends = $state<Friend[]>([]);
  let sharing = $state(false);
  let settingsLoaded = $state(false);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state('');
  let message = $state('');
  let andrew = $state('');
  let invite = $state<{ id: string; url: string } | null>(null);
  let revision = $state(0);
  let redeemed = $state('');
  const token = $derived(page.url.searchParams.get('invite') ?? '');
  $effect(() => {
    const state = $session.status; revision;
    friends = []; sharing = false; settingsLoaded = false; loading = true; error = '';
    if (state !== 'signed-in') return;
    const controller = new AbortController();
    void Promise.all([
      personal<Friend[]>('/api/profile/friends', { signal: controller.signal }),
      personal<{ share_courses: boolean }>('/api/profile/friend-visibility', { signal: controller.signal })
    ]).then(([rows, settings]) => { if (!controller.signal.aborted) { friends = rows; sharing = settings.share_courses; settingsLoaded = true; } })
      .catch(issue => { if (!controller.signal.aborted) error = issue.message; })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    return () => controller.abort();
  });
  async function act(action: () => Promise<void>, success: string) {
    busy = true; error = ''; message = '';
    try { await action(); message = success; revision++; }
    catch (issue) { error = issue instanceof Error ? issue.message : 'The request failed. Please retry.'; }
    finally { busy = false; }
  }
  function request(event: SubmitEvent) {
    event.preventDefault();
    void act(async () => { await personal('/api/profile/friends', jsonBody('POST', { andrew_id: andrew })); andrew = ''; }, 'Friend request sent.');
  }
  function redeem() {
    void act(async () => { await personal(`/api/profile/friend-invites/${encodeURIComponent(token)}/redeem`, { method: 'POST' }); redeemed = token; }, 'Invitation accepted. You are now friends.');
  }
</script>
<svelte:head><title>Friends · CMU Courses</title></svelte:head>
<section class="profile-page" aria-busy={loading || busy}>
  <header class="profile-header">
    <div class="friends-heading">
      <h1>Friends</h1>
      <button disabled={busy || loading} onclick={() => revision++}>Refresh friends and sharing</button>
    </div>
    <form class="profile-controls" onsubmit={request}>
      <label>Andrew ID<input bind:value={andrew} required maxlength="64" pattern={'[A-Za-z0-9_\\-]+'} placeholder="Your friend's Andrew ID" /></label>
      <button disabled={busy || loading}><Plus size={16} class="inline" /> Add Friend</button>
      <button type="button" disabled={busy || loading} onclick={() => act(async () => { invite = await personal('/api/profile/friend-invites', { method: 'POST' }); }, 'Invitation created. Share it with one friend; it expires in seven days.')}><Link size={16} class="inline" /> Share Link</button>
    </form>
    <label class="sharing"><input type="checkbox" checked={sharing} disabled={busy || loading || !settingsLoaded} onchange={event => { const checked = event.currentTarget.checked; event.currentTarget.checked = sharing; void act(async () => { await personal('/api/profile/friend-visibility', jsonBody('PUT', { share_courses: checked })); }, ''); }} /> Share courses in common with friends</label>
  </header>
  <div class="profile-content">
    {#if token && redeemed !== token}<div class="profile-message"><h2>Friend invitation</h2><p>Accept this invitation to become friends with its sender. Course sharing remains a separate choice.</p><button disabled={busy} onclick={redeem}>Accept invitation</button></div>{/if}
    {#if invite}<div class="profile-message"><label>Single-use invitation link<input readonly value={invite.url} onfocus={event => event.currentTarget.select()} /></label><div class="profile-controls"><button disabled={busy} onclick={async () => { try { await navigator.clipboard.writeText(invite!.url); message = 'Invitation link copied.'; } catch { error = 'Could not copy. Select and copy the link above.'; } }}>Copy link</button><button disabled={busy} onclick={() => act(async () => { await personal(`/api/profile/friend-invites/${encodeURIComponent(invite!.id)}`, { method: 'DELETE' }); invite = null; }, 'Invitation revoked.')}>Revoke link</button></div></div>{/if}
    {#if error}<div class="profile-message" role="alert">{error} <button disabled={busy} onclick={() => revision++}>Retry loading</button></div>{/if}
    {#if message}<p class="profile-message" role="status">{message}</p>{/if}
    {#if loading}<p class="profile-placeholder" role="status">Loading friends...</p>{:else if !error && !friends.length}<p class="profile-placeholder">No friends or requests yet. Add a friend or share an invitation to get started.</p>{/if}
    {#each ['incoming', 'outgoing', 'accepted'] as group}
      {@const rows = friends.filter(friend => friend.status === group)}
      {#if rows.length}<h2 class="group-title">{group === 'incoming' ? 'Incoming requests' : group === 'outgoing' ? 'Outgoing requests' : 'Your friends'}</h2>
        <div class="profile-grid friend-grid">
          {#each rows as friend (friend.id)}<article class="profile-card friend-card">
            <div class="friend-identity"><span class="avatar"><User size={28} /></span><h3>{friend.name}</h3></div>
            {#if group === 'accepted'}<p><BookOpen size={18} class="inline" /> Shared courses</p>
              {#if friend.shared_courses.length}<div class="shared">{#each friend.shared_courses as code}<a href={`/courses/${encodeURIComponent(code)}`}>{code}</a>{/each}</div>{:else}<p class="profile-placeholder">No shared courses.</p>{/if}
            {/if}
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
  .friends-heading { display: flex; align-items: center; justify-content: space-between; gap: 16px; }
  .sharing { flex-direction: row; align-items: center; gap: 10px; margin-top: 20px; }
  .group-title { margin: 20px 0 12px; }
  .friend-card { padding: 20px; }
  .friend-identity { display: flex; align-items: center; gap: 12px; margin-bottom: 20px; }
  .avatar { display: flex; align-items: center; justify-content: center; width: 48px; height: 48px; border-radius: 50%; background: var(--color-bg-secondary); color: var(--color-fg-gray); }
  .shared { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 12px; }
  .shared a { padding: 3px 8px; background: var(--color-bg-secondary); border-radius: 3px; font-size: 12px; }
</style>
