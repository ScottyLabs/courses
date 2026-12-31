<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte';
  import { beforeNavigate, goto, replaceState } from '$app/navigation';
  import { Pencil } from '@lucide/svelte';
  import { page } from '$app/state';
  import { session, loggedIn, canAccessMemberData, refreshSession } from '$lib/session';
  import { personal, jsonBody, PersonalApiError, type Term } from '$lib/profile';
  import { termLabel } from '$lib/course-offerings';
  import { scheduleCourse, scheduleContent, type Schedule, type ScheduleCourse, type FriendSchedule } from '$lib/schedules';
  import { ScheduleAutosaver } from '$lib/schedule-autosave';
  import ProfileCoursePicker from '$lib/components/ProfileCoursePicker.svelte';
  import PlannedCourses from '$lib/components/PlannedCourses.svelte';
  import ScheduleSidebar from '$lib/components/ScheduleSidebar.svelte';
  import ScheduleListing from '$lib/components/ScheduleListing.svelte';
  import ScheduleOptimizer from '$lib/components/ScheduleOptimizer.svelte';
  import SignInNotice from '$lib/components/SignInNotice.svelte';
  import '$lib/profile.css';

  let sidebarWidth = $state(320);
  let resizeStart = $state<{ x: number; width: number } | null>(null);
  function maxSidebarWidth() { return Math.max(240, Math.min(560, window.innerWidth - 480)); }
  function setSidebarWidth(value: number) {
    sidebarWidth = Math.round(Math.max(240, Math.min(maxSidebarWidth(), value)));
  }
  function rememberWidth() {
    try { localStorage.setItem('cmucourses-schedule-sidebar-width', String(sidebarWidth)); } catch { /* Keep the width for this visit. */ }
  }
  onMount(() => {
    try {
      const value = Number(localStorage.getItem('cmucourses-schedule-sidebar-width'));
      if (Number.isFinite(value) && value >= 240) setSidebarWidth(value);
    } catch { /* Use the default when storage is unavailable. */ }
  });
  function resizeKey(event: KeyboardEvent) {
    const widths: Record<string, number> = { ArrowLeft: sidebarWidth - 16, ArrowRight: sidebarWidth + 16, Home: 240, End: maxSidebarWidth() };
    if (!(event.key in widths)) return;
    event.preventDefault(); setSidebarWidth(widths[event.key]); rememberWidth();
  }
  const sessionStatus = $derived($session.status);
  const share = $derived(page.url.searchParams.get('share') || '');
  const selectedId = $derived(page.url.searchParams.get('id') || '');
  let schedules = $state<Schedule[]>([]);
  let terms = $state<Term[]>([]);
  let draft = $state<Schedule | null>(null);
  let baseline = $state('');
  let courses = $state<ScheduleCourse[]>([]);
  let loading = $state(true), courseLoading = $state(false), busy = $state(false);
  let error = $state(''), courseError = $state(''), notice = $state('');
  let conflict = $state(false), retry = $state(0), courseRetry = $state(0);
  let creating = $state(false), name = $state(''), term = $state(''), code = $state('');
  let friendPrimaryId = $state<string | null>(null), friendSettingsLoaded = $state(false);
  let friendSharingError = $state(''), friendReadError = $state('');
  let friendSchedules = $state<FriendSchedule[]>([]), friendRefresh = $state(0);
  let sharingGeneration = 0;
  onMount(() => {
    const refresh = () => { if (document.visibilityState === 'visible') friendRefresh++; };
    const timer = setInterval(refresh, 30000);
    window.addEventListener('focus', refresh);
    document.addEventListener('visibilitychange', refresh);
    return () => { clearInterval(timer); window.removeEventListener('focus', refresh); document.removeEventListener('visibilitychange', refresh); };
  });
  $effect(() => {
    const state = sessionStatus, token = share; friendRefresh;
    if (state !== 'signed-in' || token) { friendPrimaryId = null; friendSettingsLoaded = false; return; }
    const controller = new AbortController(), generation = sharingGeneration;
    void personal<{ schedule_id: string | null }>('/api/profile/schedule-sharing', { signal: controller.signal })
      .then(settings => { if (!controller.signal.aborted && generation === sharingGeneration) { friendPrimaryId = settings.schedule_id; friendSettingsLoaded = true; friendSharingError = ''; } })
      .catch(issue => { if (!controller.signal.aborted && generation === sharingGeneration) { friendSettingsLoaded = false; friendSharingError = issue instanceof Error ? issue.message : 'Friend sharing could not load.'; } });
    return () => controller.abort();
  });
  $effect(() => {
    const semester = courseTerm, state = sessionStatus, token = share; friendRefresh;
    friendReadError = '';
    if (!semester || state !== 'signed-in' || token) { friendSchedules = []; return; }
    const controller = new AbortController();
    // Clear on a term/session change, retain the view during routine refreshes.
    untrack(() => { if (friendSchedulesTerm !== semester) friendSchedules = []; });
    friendSchedulesTerm = semester;
    void personal<FriendSchedule[]>(`/api/friend-schedules?${new URLSearchParams({ term: semester })}`, { signal: controller.signal })
      .then(rows => { if (!controller.signal.aborted && JSON.stringify(rows) !== JSON.stringify(untrack(() => friendSchedules))) friendSchedules = rows; })
      .catch(issue => { if (!controller.signal.aborted) { friendSchedules = []; friendReadError = issue instanceof Error ? issue.message : 'Friend schedules could not load.'; } });
    return () => controller.abort();
  });
  let friendSchedulesTerm = '';
  function shareWithFriends(enabled: boolean) {
    if (!draft) return;
    const id = draft.id;
    void act(async () => {
      if (!await flushChanges()) return;
      sharingGeneration++;
      const settings = await personal<{ schedule_id: string | null }>(`/api/schedules/${encodeURIComponent(id)}/friend-sharing`, jsonBody('PUT', { enabled }));
      sharingGeneration++;
      friendPrimaryId = settings.schedule_id; friendSettingsLoaded = true; friendSharingError = '';
    });
  }
  let shareMenu = $state<HTMLDetailsElement>();
  let showSections = $state(false);
  let editingName = $state(false), originalName = '';
  let saving = $state(false), saveError = $state('');
  const content = $derived(draft ? scheduleContent(draft) : '');
  const courseTerm = $derived(draft?.term_id ?? '');
  const courseCodes = $derived(draft?.items.map(i => i.course_code).join(',') ?? '');
  const courseCache = new Map<string, ScheduleCourse>();
  const autosaver = new ScheduleAutosaver({
    save: (value, signal) => personal<Schedule>(`/api/schedules/${encodeURIComponent(value.id)}`, { ...jsonBody('PUT', value), signal }),
    saved: value => {
      schedules = schedules.map(s => s.id === value.id ? value : s);
      if (draft?.id !== value.id) return;
      draft.revision = value.revision;
      baseline = scheduleContent(value);
      saveError = '';
    },
    failed: issue => {
      conflict = issue instanceof PersonalApiError && issue.status === 409;
      saveError = issue instanceof Error ? issue.message : 'Changes could not save. Please retry.';
    },
    saving: active => saving = active,
  });
  onDestroy(() => autosaver.reset());
  $effect(() => {
    const changed = content !== baseline;
    const writable = !share && $loggedIn;
    if (changed && writable && !conflict) untrack(() => {
      if (draft?.name.trim()) autosaver.queue($state.snapshot(draft));
    });
  });
  async function flushChanges() {
    if (conflict) return false;
    if (draft && !share) {
      if (!draft.name.trim()) { saveError = 'Enter a schedule name.'; return false; }
      if (dirty || saving || saveError) autosaver.queue($state.snapshot(draft));
    }
    return await autosaver.flush();
  }
  function editName() { if (draft) { originalName = draft.name; editingName = true; } }
  function focusName(input: HTMLInputElement) { input.focus(); input.select(); }
  function finishName() {
    if (!draft) return;
    draft.name = draft.name.trim() || originalName;
    editingName = false;
  }

  const dirty = $derived(!!draft && scheduleContent(draft) !== baseline);
  const ready = $derived(!loading && !busy && !share && $loggedIn);
  const units = $derived(courses.reduce((sum, c) => sum + c.units, 0));
  const hours = $derived(courses.length && courses.every(c => c.hours !== null) ? courses.reduce((sum, c) => sum + (c.hours ?? 0), 0) : null);

  beforeNavigate(({ cancel, to, willUnload }) => {
    if (busy) { cancel(); return; }
    if ((!dirty && !saving) || willUnload) return;
    cancel();
    void flushChanges().then(saved => { if (saved && to) void goto(to.url); });
  });
  function unload(event: BeforeUnloadEvent) { if (dirty || saving || busy) event.preventDefault(); }
  function select(value: Schedule | null) {
    if (shareMenu) shareMenu.open = false;
    autosaver.reset(); editingName = false; saveError = '';
    draft = value ? structuredClone($state.snapshot(value)) : null;
    baseline = value ? scheduleContent(value) : '';
    conflict = false; code = ''; showSections = false; notice = '';
  }
  function switchSchedule(id: string) {
    void act(async () => {
      if (!await flushChanges()) return;
      const url = new URL(window.location.href);
      url.searchParams.delete('share');
      if (id) url.searchParams.set('id', id); else url.searchParams.delete('id');
      replaceState(url, page.state);
      select(schedules.find(s => s.id === id) ?? null);
      creating = false;
    });
  }
  function startNew() {
    void act(async () => {
      if (!await flushChanges()) return;
      select(null); creating = true; showSections = true;
    });
  }
  $effect(() => {
    const token = share, id = untrack(() => selectedId), state = sessionStatus; retry;
    if (state === 'loading') return;
    const controller = new AbortController();
    const signal = controller.signal;
    untrack(() => { courseCache.clear(); schedules = []; terms = []; select(null); loading = true; error = ''; });
    if (!token && state !== 'signed-in') { loading = false; return; }
    void (async () => {
      try {
        if (token) {
          const value = await personal<Schedule>(`/api/shared-schedules/${encodeURIComponent(token)}`, { signal });
          signal.throwIfAborted(); select(value);
        } else {
          const [list, available] = await Promise.all([
            personal<Schedule[]>('/api/schedules', { signal }), personal<Term[]>('/api/terms', { signal }),
          ]);
          signal.throwIfAborted(); schedules = list; terms = available; term = available[0]?.id ?? '';
          select(list.find(s => s.id === id) ?? (id ? null : list[0] ?? null));
          if (id && !draft) error = 'This schedule is unavailable.';
        }
      } catch (issue) { if (!signal.aborted) error = token && issue instanceof PersonalApiError && issue.status === 404 ? 'This shared schedule is unavailable or has been revoked.' : issue instanceof Error ? issue.message : 'Schedules could not load.'; }
      finally { if (!signal.aborted) loading = false; }
    })();
    return () => controller.abort();
  });
  $effect(() => {
    const semester = courseTerm, codes = courseCodes.split(',').filter(Boolean);
    const member = $canAccessMemberData, refresh = courseRetry;
    const controller = new AbortController();
    const key = (code: string) => `${member}:${semester}:${code}:${refresh}`;
    // Retain unchanged offerings and DOM while loading only newly added courses.
    courses = codes.flatMap(code => { const cached = courseCache.get(key(code)); return cached ? [cached] : []; });
    courseError = '';
    const missing = codes.filter(code => !courseCache.has(key(code)));
    courseLoading = missing.length > 0;
    if (!semester || !missing.length) return;
    void Promise.allSettled(missing.map(code => scheduleCourse(code, semester, member, controller.signal)))
      .then(results => {
        if (controller.signal.aborted) return;
        for (const result of results) if (result.status === 'fulfilled') courseCache.set(key(result.value.code), result.value);
        courses = codes.flatMap(code => { const cached = courseCache.get(key(code)); return cached ? [cached] : []; });
        if (results.some(r => r.status === 'rejected')) courseError = 'Some course details could not load.';
      }).finally(() => { if (!controller.signal.aborted) courseLoading = false; });
    return () => controller.abort();
  });
  $effect(() => {
    if (!notice) return;
    const timer = setTimeout(() => notice = '', 3500);
    return () => clearTimeout(timer);
  });
  async function act(action: () => Promise<void>) {
    if (busy) return;
    busy = true; error = ''; notice = '';
    try { await action(); }
    catch (issue) {
      if (issue instanceof PersonalApiError && issue.status === 409) conflict = true;
      error = issue instanceof Error ? issue.message : 'The change failed. Please retry.';
    } finally { busy = false; }
  }
  function accept(value: Schedule) {
    schedules = schedules.some(s => s.id === value.id) ? schedules.map(s => s.id === value.id ? value : s) : [...schedules, value];
    select(value);
  }
  function create(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim() || !term) return;
    void act(async () => {
      const value = await personal<Schedule>('/api/schedules', jsonBody('POST', { name: name.trim(), term_id: term }));
      accept(value);
      const url = new URL(window.location.href); url.searchParams.set('id', value.id); replaceState(url, page.state);
      creating = false; name = '';
    });
  }
  function changeTerm(value: string) {
    if (!draft || value === draft.term_id) return;
    if (draft.items.length && !confirm('Changing semesters removes the selected courses and sections. Continue?')) return;
    draft = { ...draft, term_id: value, items: [] }; code = '';
  }
  function reloadLatest() {
    if (!draft || (dirty && !confirm('Discard your edits and load the latest saved schedule?'))) return;
    autosaver.reset();
    const id = draft.id;
    void act(async () => {
      const list = await personal<Schedule[]>('/api/schedules');
      schedules = list;
      const latest = list.find(s => s.id === id);
      select(latest ?? null);
      if (!latest) error = 'This schedule has been deleted.';
    });
  }
  function remove() {
    if (!draft || !confirm(`Delete "${draft.name}"? This also revokes its share link.`)) return;
    const id = draft.id;
    void act(async () => {
      if (!await flushChanges()) return;
      await personal(`/api/schedules/${encodeURIComponent(id)}`, { method: 'DELETE' });
      schedules = schedules.filter(s => s.id !== id);
      sharingGeneration++;
      if (friendPrimaryId === id) friendPrimaryId = null;
      select(null);
      const url = new URL(window.location.href); url.searchParams.delete('id');
      replaceState(url, page.state);
    });
  }
  function sharing(revoke: boolean) {
    if (!draft) return;
    const id = draft.id;
    void act(async () => {
      if (!await flushChanges()) return;
      let token: string | null = null;
      if (revoke) await personal(`/api/schedules/${encodeURIComponent(id)}/share`, { method: 'DELETE' });
      else token = (await personal<{ share_id: string }>(`/api/schedules/${encodeURIComponent(id)}/share`, { method: 'POST' })).share_id;
      if (draft?.id === id) draft.share_id = token;
      schedules = schedules.map(s => s.id === id ? { ...s, share_id: token } : s);
      notice = revoke ? 'Share link revoked.' : '';
      if (revoke && shareMenu) shareMenu.open = false;
    });
  }
  function shareUrl(token: string) { return `${window.location.origin}/schedules?${new URLSearchParams({ share: token })}`; }
  function copyLink() {
    if (!draft?.share_id) return;
    const url = shareUrl(draft.share_id);
    void act(async () => { await navigator.clipboard.writeText(url); notice = 'Link copied.'; });
  }
  function add(event: SubmitEvent) {
    event.preventDefault();
    addCourse(code);
  }
  function addCourse(selected: string) {
    if (!draft || !selected || draft.items.length >= 50) return;
    if (draft.items.some(i => i.course_code === selected)) { error = 'That course is already in this schedule.'; return; }
    draft = { ...draft, items: [...draft.items, { course_code: selected, section_ids: [] }] };
    if (code === selected) code = '';
    showSections = true;
  }
  function downloadDraft() {
    const blob = new Blob([JSON.stringify($state.snapshot(draft), null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob), anchor = document.createElement('a');
    anchor.href = url; anchor.download = 'schedule-draft.json'; anchor.click(); URL.revokeObjectURL(url);
  }
</script>

<svelte:head><title>{draft?.name || 'Schedules'} · CMU Courses</title></svelte:head>
<svelte:window onbeforeunload={unload} />
<main class="profile-page schedules-page" class:resizing={!!resizeStart} style:--sidebar-width={`${sidebarWidth}px`} aria-busy={loading || busy}>
  <aside class="schedule-sidebar" class:sections-open={showSections}>
    <div class="sidebar-heading"><h1>{share ? 'Shared schedule' : 'Schedules'}</h1>{#if ready}<button onclick={startNew}>New</button>{/if}{#if draft || $loggedIn}<button class="mobile-sections" aria-expanded={showSections} onclick={() => showSections = !showSections}>{showSections ? 'Calendar' : 'Options'}</button>{/if}</div>
    {#if !share && $loggedIn}<a class="degree-link" href="/schedules/degree">Four-year degree plans <span aria-hidden="true">&rarr;</span></a>{/if}
    <div class="sidebar-controls">
    {#if !share && $loggedIn && !loading}
      <label>Schedule<select aria-label="Schedule" value={draft?.id ?? ''} disabled={busy} onchange={event => switchSchedule(event.currentTarget.value)}><option value="">Select schedule</option>{#each schedules as s (s.id)}<option value={s.id}>{s.name} · {termLabel(s.term_id)}</option>{/each}</select></label>
      {#if creating || (!schedules.length && !error)}
        <form class="create-form" onsubmit={create}>
          <label>Name<input required maxlength="120" bind:value={name} disabled={busy} placeholder="My schedule" /></label>
          <label>Semester<select required bind:value={term} disabled={busy}><option value="" disabled>Select semester</option>{#each terms as t}<option value={t.id}>{t.label || termLabel(t.id)}</option>{/each}</select></label>
          <button disabled={busy || !name.trim() || !term}>Create schedule</button>
        </form>
      {/if}
    {/if}
    {#if draft}
      <div class="section-heading"><h2>Schedule Calendar</h2></div>
      {#if share}<p class="semester">{termLabel(draft.term_id)}</p>{:else}<label class="semester">Semester<select aria-label="Schedule semester" value={draft.term_id} disabled={!ready} onchange={event => { const element = event.currentTarget; changeTerm(element.value); element.value = draft?.term_id ?? ''; }}>{#each terms as t}<option value={t.id}>{t.label || termLabel(t.id)}</option>{/each}</select></label>{/if}
      <div class="sections-body">
        <ScheduleSidebar schedule={draft} {courses} {friendSchedules} readonly={!!share} disabled={!ready} onchange={value => draft = value} />
      </div>
    {/if}
    </div>
  </aside>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (A focusable window splitter uses separator with value attributes and keyboard resizing.) -->
  <div class="sidebar-resizer" role="separator" aria-label="Resize schedule sidebar" aria-orientation="vertical"
    aria-valuemin={240} aria-valuemax={560} aria-valuenow={sidebarWidth} tabindex="0" onkeydown={resizeKey}
    onpointerdown={event => { if (event.button !== 0) return; event.preventDefault(); event.currentTarget.focus(); event.currentTarget.setPointerCapture(event.pointerId); resizeStart = { x: event.clientX, width: sidebarWidth }; }}
    onpointermove={event => { if (resizeStart) setSidebarWidth(resizeStart.width + event.clientX - resizeStart.x); }}
    onpointerup={event => { resizeStart = null; rememberWidth(); event.currentTarget.releasePointerCapture(event.pointerId); }}
    onlostpointercapture={() => resizeStart = null}></div>
  <section class="schedule-main" aria-label="Schedule builder">
    {#if loading}<p class="muted" role="status">Loading schedules...</p>
    {:else if !share && !$loggedIn}
      {#if $session.status === 'unavailable'}<p class="muted">Sign-in could not be checked. <button onclick={refreshSession}>Retry</button></p>{:else}<h2>Your schedules</h2><SignInNotice message="build and save schedules" />{/if}
    {/if}
    {#if error || saveError}<div class="profile-message" role="alert">{saveError || error} {#if conflict}<button disabled={busy} onclick={reloadLatest}>Load latest</button><button disabled={busy} onclick={downloadDraft}>Download my draft</button>{:else if saveError}<button disabled={busy || saving} onclick={() => void flushChanges()}>Retry saving</button>{:else if !draft}<button disabled={busy} onclick={() => retry++}>Retry</button>{/if}</div>{/if}
    {#if draft}
      <header class="builder-header">
        <div class="builder-title">
          <div class="title-actions">
            {#if editingName && !share}
              <form class="rename-form" onsubmit={event => { event.preventDefault(); finishName(); }}>
                <input use:focusName aria-label="Schedule name" maxlength="120" required bind:value={draft.name} disabled={!ready}
                  onblur={finishName} onkeydown={event => { if (event.key === 'Escape') { draft!.name = originalName; editingName = false; } }} />
              </form>
            {:else}<h1 title={draft.name}>{draft.name}</h1>{#if !share}<button class="compact-action" aria-label="Edit name" title="Edit name" disabled={!ready} onclick={editName}><Pencil size={16} aria-hidden="true" /></button>{/if}{/if}

          </div>
          {#if !share}<label class="friend-sharing"><input type="checkbox" checked={friendPrimaryId === draft.id} disabled={!ready || !friendSettingsLoaded} onchange={event => { const checked = event.currentTarget.checked; event.currentTarget.checked = friendPrimaryId === draft?.id; shareWithFriends(checked); }} /> Share with friends</label>{/if}
          <div class="actions">{#if share}<span class="muted">Read only</span>{:else}<span class="save-status muted" role="status">{saveError ? 'Not saved' : saving || dirty ? 'Saving...' : 'Saved'}</span><button disabled={!ready} onclick={remove}>Delete</button>{/if}</div>
        </div>
        {#if !share}
          <div class="course-toolbar">
          <form class="add-course" onsubmit={add}>
            {#key draft.id}<ProfileCoursePicker bind:value={code} term={draft.term_id} {friendSchedules} fullHistory disabled={!ready || draft.items.length >= 50} />{/key}
            <button disabled={!ready || !code || draft.items.length >= 50}>Add course</button>
          </form>
              <details class="share-menu" bind:this={shareMenu} ontoggle={event => { if (event.currentTarget.open && !draft?.share_id && ready && !conflict) sharing(false); }}>
                <summary aria-disabled={!ready} onclick={event => { if (!ready) event.preventDefault(); }}>Share</summary>
                <div class="share-panel">
                  {#if draft.share_id}
                    <label><span class="sr-only">Read-only share link</span><input aria-label="Read-only share link" readonly value={shareUrl(draft.share_id)} onclick={event => event.currentTarget.select()} /></label>
                    <div><button disabled={!ready} onclick={copyLink}>Copy link</button><button disabled={!ready} onclick={() => sharing(true)}>Revoke</button></div>
                  {:else if busy || (!error && !saveError && !conflict)}<p class="muted" role="status">Creating link...</p>{:else}<p class="muted">Link unavailable.</p><button disabled={!ready || conflict} onclick={() => sharing(false)}>Retry</button>{/if}
                </div>
              </details>
          </div>
          <PlannedCourses schedule={draft} disabled={!ready} add={addCourse} />
        {/if}
        <div class="summary"><span>{draft.items.length} {draft.items.length === 1 ? 'course' : 'courses'}</span><span>{units.toLocaleString(undefined, { maximumFractionDigits: 1 })} units</span>{#if hours !== null}<span>{hours.toFixed(1)} hrs/week</span>{/if}{#if courseLoading}<span role="status">Loading sections...</span>{/if}</div>

      </header>
      <div class="calendar-area">
        {#if friendSharingError}<p class="muted" role="alert">{friendSharingError} <button onclick={() => friendRefresh++}>Retry friend sharing</button></p>{/if}
        {#if friendReadError}<p class="muted" role="alert">{friendReadError} <button onclick={() => friendRefresh++}>Retry friend schedules</button></p>{/if}
        {#if courseError}<p class="muted" role="alert">{courseError} <button onclick={() => courseRetry++}>Retry</button></p>{/if}
        {#if share || !draft.items.length || courseLoading || courseError}
          <ScheduleListing items={draft.items} {courses} />
        {:else}
          {#key draft.id}
            <ScheduleOptimizer items={draft.items} {courses} disabled={!ready || conflict}
              onapply={items => { if (draft) draft.items = items; }} />
          {/key}
        {/if}
      </div>
    {:else if !loading && !error && $loggedIn}<p class="muted">{schedules.length ? 'Select a schedule or create one.' : 'Create your first schedule.'}</p>{/if}
  </section>
</main>
{#if notice}<div class="schedule-toast" role="status">{notice}<button aria-label="Dismiss notification" onclick={() => notice = ''}>×</button></div>{/if}

<style>
  .schedules-page { display: grid; grid-template-columns: var(--sidebar-width) 6px minmax(0, 1fr); }
  .sidebar-resizer { cursor: col-resize; background: var(--color-bg-primary); border-right: 1px solid var(--color-border); touch-action: none; }
  .sidebar-resizer:hover, .sidebar-resizer:focus-visible, .resizing .sidebar-resizer { background: var(--color-brand); outline: none; }
  .resizing { user-select: none; cursor: col-resize; }
  .schedule-sidebar { padding: 24px; background: var(--color-bg-primary); border-right: 1px solid var(--color-border); min-width: 0; }
  .sidebar-heading, .section-heading, .builder-title, .actions { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
  .sidebar-heading { margin-bottom: 20px; }
  .degree-link { display: flex; justify-content: space-between; align-items: center; color: var(--color-brand); font-size: 14px; font-weight: 500; padding: 8px 0; margin-bottom: 12px; }
  .degree-link:hover { text-decoration: underline; }
  .create-form { display: grid; gap: 12px; margin-top: 20px; }
  .section-heading { margin-top: 24px; border-top: 1px solid var(--color-border); padding-top: 24px; }
  .semester { margin: 8px 0 16px; color: var(--color-fg-gray); font-size: 13px; }
  .schedule-main { min-width: 0; padding: 24px 32px; }
  .builder-header { padding-bottom: 24px; }
  .builder-title { flex-wrap: wrap; }
  .title-actions { display: flex; flex: 1; align-items: center; gap: 8px; min-width: 0; }
  .title-actions h1 { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .rename-form { flex: 1; min-width: 100px; max-width: 400px; }
  .rename-form input { width: 100%; font-size: 20px; font-weight: 500; }
  .compact-action { display: grid; place-items: center; flex-shrink: 0; min-width: 36px; padding: 6px; }
  .friend-sharing { display: flex; flex-direction: row; align-items: center; gap: 7px; font-size: 13px; }
  .friend-sharing input { accent-color: var(--color-brand); }
  .save-status { width: 76px; text-align: right; }
  .share-menu { position: relative; flex-shrink: 0; }
  .share-menu summary { cursor: pointer; padding: 7px 14px; border: 1px solid var(--color-border-strong); border-radius: 20px; font-size: 13px; list-style: none; }
  .share-menu summary::-webkit-details-marker { display: none; }
  .share-menu summary:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  .share-panel { position: absolute; top: calc(100% + 8px); right: 0; width: min(320px, calc(100vw - 40px)); padding: 12px; border: 1px solid var(--color-border-strong); border-radius: 8px; background: var(--color-bg-primary); box-shadow: 0 4px 16px #0002; z-index: 25; }
  .share-panel input { width: 100%; font-size: 12px; }
  .share-panel > div { display: flex; gap: 8px; margin-top: 8px; }
  .course-toolbar { display: flex; align-items: end; justify-content: space-between; gap: 12px; margin-top: 20px; }
  .add-course { display: flex; flex: 1; min-width: 0; align-items: end; gap: 12px; }
  .summary { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; margin-top: 16px; font-size: 13px; }
  .summary { color: var(--color-fg-gray); }
  .muted { color: var(--color-fg-gray); font-size: 13px; line-height: 20px; }
  .mobile-sections { display: none; }
  .schedule-toast { position: fixed; z-index: 70; top: 100px; right: 20px; display: flex; align-items: center; gap: 16px; padding: 12px 16px; border: 1px solid var(--color-border-strong); border-radius: 8px; background: var(--color-bg-primary); color: var(--color-fg-black); box-shadow: 0 4px 16px #0002; font-size: 13px; }
  .schedule-toast button { font-size: 22px; cursor: pointer; }
  @media (max-width: 900px) {
    .schedules-page { grid-template-columns: minmax(0, 1fr); }
    .sidebar-resizer { display: none; }
    .schedule-sidebar { border-right: 0; border-bottom: 1px solid var(--color-border); padding: 20px; }
    .schedule-main { padding: 20px; }
    .mobile-sections { display: block; }
    .sidebar-controls { display: none; }
    .sections-open .sidebar-controls { display: block; }
    .sections-body { margin-top: 16px; }
    .sidebar-heading { margin-bottom: 0; }
    .sections-open .sidebar-heading { margin-bottom: 20px; }
    .section-heading { margin-top: 16px; padding-top: 16px; }
    .semester { margin-bottom: 0; }
  }
  @media (max-width: 480px) { .title-actions { flex-basis: 100%; } .actions { margin-left: auto; } .share-panel { position: fixed; top: auto; left: 20px; right: 20px; margin-top: 8px; } .course-toolbar { display: grid; grid-template-columns: minmax(0, 1fr) auto; } .add-course { display: contents; } .add-course :global(.course-picker) { width: 100%; grid-column: 1 / -1; } .add-course > button { justify-self: start; } .actions { flex-wrap: wrap; } }
</style>
