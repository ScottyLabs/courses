<script lang="ts">
  import { page } from '$app/state';
  import { session, canAccessMemberData } from '$lib/session';
  import { loadCoursePage, type CoursePage } from '$lib/course-page';
  import { loadSaved, setSaved } from '$lib/saved-courses';
  import CourseListing from '$lib/components/CourseListing.svelte';
  import CourseFceHistory from '$lib/components/CourseFceHistory.svelte';
  let details = $state<CoursePage | null>(null);
  let loading = $state(true);
  let error = $state('');
  let revision = $state(0);
  let saved = $state(false);
  let saving = $state(false);
  let saveError = $state('');
  const code = $derived(page.params.code ?? '');
  $effect(() => {
    const status = $session.status;
    const member = $canAccessMemberData;
    const course = code;
    revision;
    details = null; error = ''; loading = true; saved = false; saveError = '';
    if (status === 'loading') return;
    const controller = new AbortController();
    void loadCoursePage(course, member, controller.signal)
      .then(result => { if (!controller.signal.aborted) details = result; })
      .catch((reason: unknown) => { if (!controller.signal.aborted) error = reason instanceof Error ? reason.message : 'Course details could not be loaded.'; })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    void loadSaved(member, controller.signal)
      .then(codes => { if (!controller.signal.aborted) saved = codes.includes(course); })
      .catch(() => { /* Reading saved state must not prevent the course from loading. */ });
    return () => controller.abort();
  });
  async function toggleSaved() {
    if (saving) return;
    const target = !saved;
    const course = code;
    saving = true; saveError = '';
    try { await setSaved(course, target, $canAccessMemberData); if (code === course) saved = target; }
    catch (reason) { if (code === course) saveError = reason instanceof Error ? reason.message : 'Saving failed. Please retry.'; }
    finally { saving = false; }
  }
</script>

<svelte:head><title>{details ? `${details.course.code} ${details.course.name}` : code} · CMU Courses</title></svelte:head>
<main class="course-page">
  <a class="back" href="/courses">All courses</a>
  {#if loading}<div class="message" role="status">Loading course...</div>
  {:else if error}<div class="message" role="alert">{error} <button onclick={() => revision++}>Retry</button></div>
  {:else if !details}<div class="message"><h1>Course not found</h1><p>This course is not in the published catalog. Try searching for its course number.</p></div>
  {:else}
    {#if saveError}<p role="alert">{saveError}</p>{/if}
    <CourseListing course={details.course} {saved} {saving} ontoggle={toggleSaved} detail>
      {#if details.antirequisites.length}<p class="additional"><strong>Antirequisites:</strong> {details.antirequisites.join(', ')}</p>{/if}
      {#if details.geneds.length}<details class="geneds"><summary>General education ({details.geneds.length} matching requirements)</summary><ul>{#each details.geneds as gened}<li>{gened}</li>{/each}</ul></details>{/if}
      {#if details.syllabi.length}<div class="additional"><strong>Syllabi:</strong> {#each details.syllabi as syllabus}<a href={syllabus.url} target="_blank" rel="noreferrer">{syllabus.label}</a>{/each}</div>{/if}
      {#key code}<CourseFceHistory {code} />{/key}
    </CourseListing>
  {/if}
</main>
<style>
  .course-page { width: 100%; max-width: 1160px; min-width: 0; flex: 1; margin: 0 auto; padding: 28px 32px 48px; color: var(--color-fg-black); }
  .back { display: inline-block; margin-bottom: 16px; font-size: 14px; color: var(--color-fg-gray); }
  a, button { text-decoration: underline; text-underline-offset: 3px; }
  button { cursor: pointer; }
  .message { padding: 32px; border: 1px solid var(--color-border); border-radius: 10px; background: var(--color-bg-primary); font-size: 16px; line-height: 24px; }
  h1 { font-size: 20px; font-weight: 600; margin-bottom: 12px; }
  .geneds { margin-top: 16px; font-size: 14px; line-height: 22px; }
  summary { cursor: pointer; font-weight: 500; }
  ul { margin: 12px 0 0 20px; list-style: disc; }
  li { margin-bottom: 8px; }
  .additional { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 16px; font-size: 14px; line-height: 22px; }
  a:focus-visible, button:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media(max-width:560px) { .course-page { padding: 20px 12px 32px; } }
</style>
