<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { page } from '$app/state';
  import { replaceState } from '$app/navigation';
  import { canAccessMemberData, session } from '$lib/session';
  import { getInstructor } from '$lib/catalog-sqlite';
  import type { InstructorDetails } from '$lib/instructor-details';
  import type { InstructorHistoryFilters } from '$lib/instructor-history';
  import InstructorCard from '$lib/components/InstructorCard.svelte';
  import InstructorFilters from '$lib/components/InstructorFilters.svelte';
  import SignInNotice from '$lib/components/SignInNotice.svelte';
  import '$lib/instructor-pages.css';

  let instructor = $state<InstructorDetails | null>(null);
  let loading = $state(true);
  let error = $state('');
  let revision = $state(0);
  let showFilters = $state(true);
  let filters = $state<InstructorHistoryFilters>(untrack(() => ({
    semesters: ['2', '4', '6', 'all'].includes(page.url.searchParams.get('semesters') ?? '') ? page.url.searchParams.get('semesters')! : '4',
    seasons: page.url.searchParams.get('seasons')?.replace(/[^SMF]/gu, '') ?? 'FSM',
    courses: page.url.searchParams.get('courses')?.split(',').filter(Boolean) ?? [],
  })));
  const back = $derived.by(() => {
    const params = new URLSearchParams(page.url.search);
    params.delete('courses');
    return `/instructors${params.size ? `?${params}` : ''}`;
  });
  onMount(() => { showFilters = !matchMedia('(max-width: 760px)').matches; });
  function updateFilters(value: InstructorHistoryFilters) {
    filters = value;
    const params = new URLSearchParams(page.url.search);
    params.set('semesters', value.semesters);
    params.set('seasons', value.seasons);
    if (value.courses.length) params.set('courses', value.courses.join(','));
    else params.delete('courses');
    replaceState(`${page.url.pathname}?${params}`, {});
  }
  $effect(() => {
    $session;
    const member = $canAccessMemberData;
    const id = page.params.id ?? '';
    revision;
    instructor = null; error = ''; loading = member;
    if (!member) return;
    const controller = new AbortController();
    void getInstructor({ id, signal: controller.signal })
      .then(result => { if (!controller.signal.aborted) instructor = result; })
      .catch((reason: unknown) => { if (!controller.signal.aborted) error = reason instanceof Error ? reason.message : 'Instructor details could not be loaded.'; })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    return () => controller.abort();
  });
</script>

<svelte:head><title>{instructor?.name ?? 'Instructor'} · CMU Courses</title></svelte:head>

<main class="instructor-browser" class:filters-hidden={!showFilters}>
  {#if showFilters}<InstructorFilters {filters} courses={instructor?.courses ?? []} disabled={!$canAccessMemberData || loading} onfilter={updateFilters} onhide={() => showFilters = false} />{/if}
  <section class="instructor-content" aria-label="Instructor details">
    <div class="instructor-cards">
      {#if !showFilters}<button class="instructor-show-filters" style="justify-self:start;margin:0" onclick={() => showFilters = true}>Show filters</button>{/if}
      {#if $session.status === 'loading'}<p class="instructor-message" role="status">Checking CMU sign-in...</p>
      {:else if !$canAccessMemberData}<div class="instructor-message"><SignInNotice message="view this instructor's courses and teaching history" /></div>
      {:else if loading}<p class="instructor-message" role="status">Loading instructor...</p>
      {:else if error}<p class="instructor-message" role="alert">{error} <button onclick={() => revision++}>Retry</button></p>
      {:else if !instructor}<div class="instructor-message"><h1>Instructor not found</h1><p>Try searching for another name in the instructor directory.</p></div>
      {:else}
        <InstructorCard {instructor} details={instructor} {filters} detail />
      {/if}
      <a class="instructor-back" href={back}>All instructors</a>
    </div>
  </section>
</main>
