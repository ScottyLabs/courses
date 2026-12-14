<script lang="ts">
  import { session, loggedIn, canAccessMemberData } from '$lib/session';
  import { loadSaved, readLocalSaved, setSaved, importLocalSaved } from '$lib/saved-courses';
  import { personal, PersonalApiError, jsonBody, profileCourse, type ProfileCourse, type Term } from '$lib/profile';
  import { termLabel, newestTerms } from '$lib/course-offerings';
  import CourseCard from './CourseCard.svelte';
  import ProfileCoursePicker from './ProfileCoursePicker.svelte';
  import '$lib/profile.css';

  let { status }: { status: 'saved' | 'taking' | 'taken' } = $props();
  const title = $derived(status === 'saved' ? 'Saved Courses' : status === 'taking' ? 'Currently Taking' : 'Courses Taken');
  let courses = $state<ProfileCourse[]>([]);
  let saved = $state<string[]>([]);
  let local = $state<string[]>([]);
  let terms = $state<Term[]>([]);
  let loading = $state(true);
  let error = $state('');
  let busy = $state(false);
  let revision = $state(0);
  let department = $state('');
  let level = $state('');
  let semester = $state('');
  let code = $state('');
  let term = $state('');
  const departments = $derived([...new Set(courses.map(c => c.department))].sort());
  const semesters = $derived(newestTerms([...new Set(courses.map(c => c.term_id).filter(Boolean))]));
  const visible = $derived(courses.filter(c => (!department || c.department === department) && (!level || c.code[3] === level) && (!semester || c.term_id === semester)));

  $effect(() => {
    const state = $session.status;
    const member = $canAccessMemberData;
    status; revision;
    courses = []; saved = []; local = []; error = ''; loading = true;
    if (state !== 'signed-in' && state !== 'signed-out') return;
    const controller = new AbortController();
    const signal = controller.signal;
    void (async () => {
      try {
        const account = state === 'signed-in';
        const stars = status === 'saved' && account ? [] : await loadSaved(account, signal);
        let rows: ProfileCourse[];
        if (status === 'saved' && !account) {
          // Keep unavailable local codes visible and removable if the catalog changes.
          rows = await Promise.all(stars.map(async code => {
            try { return profileCourse(await personal(`/api/courses/${encodeURIComponent(code)}`, { signal }), member); }
            catch (issue) {
              if (signal.aborted || !(issue instanceof PersonalApiError) || issue.status !== 404) throw issue;
              return { code, id: code, name: 'Course details unavailable', catalogUnavailable: true, department: '', units: 0, description: '', prerequisites: '', corequisites: [], offeredTerms: [], hoursPerWeek: null, overallCourse: null, instructors: [], locations: [], term_id: '' };
            }
          }));
        } else {
          const data = await personal<unknown[]>(`/api/profile/courses?status=${status}`, { signal });
          rows = data.map(item => profileCourse(item, member));
        }
        const available = status === 'saved' ? [] : await personal<Term[]>('/api/terms', { signal });
        signal.throwIfAborted();
        courses = rows; saved = stars; terms = available;
        local = account ? readLocalSaved() : [];
      } catch (issue) { if (!signal.aborted) error = issue instanceof Error ? issue.message : 'Courses could not be loaded.'; }
      finally { if (!signal.aborted) loading = false; }
    })();
    return () => controller.abort();
  });
  async function act(action: () => Promise<void>) {
    busy = true; error = '';
    try { await action(); revision++; }
    catch (issue) { error = issue instanceof Error ? issue.message : 'The change failed. Please retry.'; }
    finally { busy = false; }
  }
  function remove(course: ProfileCourse) {
    void act(async () => {
      if (status === 'saved') await setSaved(course.code, false, $loggedIn);
      else await personal(`/api/profile/courses/${encodeURIComponent(course.code)}?${new URLSearchParams({ status, term_id: course.term_id })}`, { method: 'DELETE' });
    });
  }
  function add(event: SubmitEvent) {
    event.preventDefault();
    if (!code || !term) return;
    void act(async () => {
      await personal(`/api/profile/courses/${encodeURIComponent(code.trim())}`, jsonBody('PUT', { status, term_id: term }));
      code = '';
    });
  }
  function importLocal() {
    void act(async () => {
      // Remove only successful imports; retrying a partial import is safe.
      try { await importLocalSaved(); } finally { local = readLocalSaved(); }
    });
  }
</script>

<svelte:head><title>{title} · CMU Courses</title></svelte:head>
<section class="profile-page" aria-busy={loading || busy}>
  <header class="profile-header">
    <h1>{title}</h1>
    <div class="profile-controls">
      <label>Department<select bind:value={department}><option value="">All departments</option>{#each departments as name}<option value={name}>{name || 'Unknown department'}</option>{/each}</select></label>
      <label>Course Level<select bind:value={level}><option value="">All levels</option>{#each ['0','1','2','3','4','5','6','7','8','9'] as n}<option value={n}>{n}00</option>{/each}</select></label>
      {#if status !== 'saved'}<label>Semester<select bind:value={semester}><option value="">All semesters</option>{#each semesters as id}<option value={id}>{termLabel(id)}</option>{/each}</select></label>{/if}
      {#if department || level || semester}<button onclick={() => { department = ''; level = ''; semester = ''; }}>Clear filters</button>{/if}
    </div>
    {#if status !== 'saved'}
      <form class="profile-controls" onsubmit={add}>
        <ProfileCoursePicker bind:value={code} {term} disabled={busy || loading} />
        <label>Semester<select bind:value={term} required><option value="" disabled>Select semester</option>{#each terms as t}<option value={t.id}>{t.label || termLabel(t.id)}</option>{/each}</select></label>
        <button disabled={busy || loading || !term || !code}>Add course</button>
      </form>
    {/if}
  </header>
  <div class="profile-content">
    {#if status === 'saved' && $session.status === 'signed-out'}<p class="profile-message">These saves are stored in this browser. <a href="/auth/login" data-sveltekit-reload>Sign in with CMU</a> to save to your account.</p>{/if}
    {#if status === 'saved' && local.length}<div class="profile-message"><p>{local.length} saved courses from this browser are separate from your account.</p><button disabled={busy} onclick={importLocal}>Import browser saves</button><p class="profile-note">Import adds them to this account and clears each successfully imported browser save.</p></div>{/if}
    {#if error}<div class="profile-message" role="alert">{error} <button disabled={busy} onclick={() => revision++}>Retry loading</button></div>{/if}
    {#if loading}<p class="profile-placeholder" role="status">Loading courses...</p>
    {:else if !error && !courses.length}<p class="profile-placeholder">No {status === 'saved' ? 'saved courses yet. Star a course to keep it here.' : 'courses recorded yet. Add a course above to get started.'} <a href="/">Browse courses</a></p>
    {:else if !error && !visible.length}<p class="profile-placeholder">No courses match these filters.</p>{/if}
    <div class="profile-grid">
      {#each visible as course (course.id)}
        <article class="profile-card">
          <CourseCard {...course} embedded units={course.catalogUnavailable ? undefined : course.units} hoursPerWeek={course.hoursPerWeek ?? undefined} />
          <div class="profile-actions">
            {#if course.term_id}<span>{termLabel(course.term_id)}</span>{/if}
            <button disabled={busy} onclick={() => remove(course)} aria-label={`Remove ${course.code}${course.term_id ? ` from ${termLabel(course.term_id)}` : ' from saved courses'}`}>Remove</button>
            {#if status !== 'saved'}<button disabled={busy} aria-pressed={saved.includes(course.code)} onclick={() => act(async () => { await setSaved(course.code, !saved.includes(course.code), true); })}>{saved.includes(course.code) ? 'Unsave' : 'Save course'}</button>{/if}
          </div>
        </article>
      {/each}
    </div>
  </div>
</section>
