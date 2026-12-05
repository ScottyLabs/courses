<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { page as route } from '$app/state';
  import { replaceState } from '$app/navigation';
  import { canAccessMemberData, session } from '$lib/session';
  import { getInstructor, listInstructors } from '$lib/catalog-sqlite';
  import type { CatalogInstructor } from '$lib/catalog-reader';
  import type { InstructorDetails } from '$lib/instructor-details';
  import type { InstructorHistoryFilters } from '$lib/instructor-history';
  import InstructorCard from '$lib/components/InstructorCard.svelte';
  import InstructorFilters from '$lib/components/InstructorFilters.svelte';
  import DesignIcon from '$lib/components/DesignIcon.svelte';
  import SignInNotice from '$lib/components/SignInNotice.svelte';
  import '$lib/instructor-pages.css';

  let query = $state(untrack(() => route.url.searchParams.get('q') ?? ''));
  let page = $state(untrack(() => {
    const value = Number(route.url.searchParams.get('page') ?? 1);
    return Number.isSafeInteger(value) && value > 0 ? value : 1;
  }));
  let filters = $state<InstructorHistoryFilters>(untrack(() => ({ semesters: ['2', '4', '6', 'all'].includes(route.url.searchParams.get('semesters') ?? '') ? route.url.searchParams.get('semesters')! : '4', seasons: route.url.searchParams.get('seasons')?.replace(/[^SMF]/gu, '') ?? 'FSM', courses: [] })));
  let showFilters = $state(true);
  let showHistory = $state(true);
  let items = $state<CatalogInstructor[]>([]);
  let nextPage = $state<number | null>(null);
  let total = $state(0);
  let loading = $state(false);
  let error = $state('');
  let revision = $state(0);
  let details = $state<Record<string, InstructorDetails | null>>({});
  let detailErrors = $state<Record<string, string>>({});
  let pending = $state<Record<string, boolean>>({});
  let activeRequest: AbortController | undefined;
  onMount(() => { showFilters = !matchMedia('(max-width: 760px)').matches; });
  function params() {
    const value = new URLSearchParams();
    if (query) value.set('q', query);
    if (page > 1) value.set('page', String(page));
    if (filters.semesters !== '4') value.set('semesters', filters.semesters);
    if (filters.seasons !== 'FSM') value.set('seasons', filters.seasons);
    return value;
  }
  function syncUrl() {
    const value = params();
    replaceState(`/instructors${value.size ? `?${value}` : ''}`, {});
  }
  function updateFilters(value: InstructorHistoryFilters) { filters = value; syncUrl(); }
  async function loadDetails(id: string, signal = activeRequest?.signal) {
    if (!signal || signal.aborted) return;
    pending[id] = true; detailErrors[id] = '';
    try {
      const result = await getInstructor({ id, signal });
      if (!signal.aborted) details[id] = result;
    } catch (reason) {
      if (!signal.aborted) detailErrors[id] = reason instanceof Error ? reason.message : 'Teaching history could not be loaded.';
    } finally { if (!signal.aborted) pending[id] = false; }
  }
  $effect(() => {
    $session;
    const member = $canAccessMemberData;
    const search = query;
    const currentPage = page;
    revision;
    items = []; error = ''; nextPage = null;
    if (!member) { loading = false; details = {}; detailErrors = {}; pending = {}; total = 0; return; }
    const controller = new AbortController();
    activeRequest = controller;
    loading = true;
    const timer = setTimeout(() => {
      void listInstructors({ search, page: currentPage, pageSize: 12, signal: controller.signal })
        .then(result => {
          if (controller.signal.aborted) return;
          items = result.items; total = result.total; nextPage = result.nextPage;
          for (const instructor of result.items) if (!details[instructor.id]) void loadDetails(instructor.id, controller.signal);
        })
        .catch((reason: unknown) => { if (!controller.signal.aborted) error = reason instanceof Error ? reason.message : 'Instructor data is unavailable.'; })
        .finally(() => { if (!controller.signal.aborted) loading = false; });
    }, 200);
    return () => { clearTimeout(timer); controller.abort(); };
  });
</script>

<svelte:head><title>Instructors · CMU Courses</title></svelte:head>

<main class="instructor-browser" class:filters-hidden={!showFilters}>
  {#if showFilters}<InstructorFilters {filters} disabled={!$canAccessMemberData} onfilter={updateFilters} onhide={() => showFilters = false} />{/if}
  <section class="instructor-content" aria-label="Instructor search">
    <div class="instructor-search-header">
      <h1 class="instructor-sr-only">Instructors</h1>
      {#if !showFilters}<button class="instructor-show-filters" onclick={() => showFilters = true}>Show filters</button>{/if}
      <form class="instructor-search-form" role="search" onsubmit={event => event.preventDefault()}>
        <DesignIcon name="search" size={24} />
        <input type="search" aria-label="Search instructors" value={query} maxlength="256" oninput={event => { query = event.currentTarget.value; page = 1; syncUrl(); }} placeholder="Search instructors by ID, name or department..." />
      </form>
      <div class="instructor-toolbar">
        <p role="status">{loading ? 'Searching...' : error ? 'Search unavailable' : $canAccessMemberData ? `${total.toLocaleString()} ${total === 1 ? 'result' : 'results'}` : 'Sign in to browse instructors'}</p>
        <label><span class="instructor-sr-only">Show instructor cards</span><select aria-label="Show instructor cards" bind:value={showHistory}><option value={true}>Teaching history</option><option value={false}>Summary cards</option></select></label>
      </div>
    </div>
    <div class="instructor-cards" aria-busy={loading}>
      {#if $session.status === 'loading'}<p class="instructor-message" role="status">Checking CMU sign-in...</p>
      {:else if !$canAccessMemberData}<div class="instructor-message"><SignInNotice message="search instructors and view their teaching history" /></div>
      {:else if loading}<p class="instructor-message" role="status">Loading instructors...</p>
      {:else if error}<p class="instructor-message" role="alert">{error} <button onclick={() => revision++}>Retry</button></p>
      {:else}
        {#each items as instructor (instructor.id)}
          <InstructorCard {instructor} details={details[instructor.id]} loading={pending[instructor.id]} error={detailErrors[instructor.id]} {filters} {showHistory} href={`/instructors/${encodeURIComponent(instructor.id)}${params().size ? `?${params()}` : ''}`} onretry={() => { void loadDetails(instructor.id); }} />
        {:else}<div class="instructor-message"><h2>No instructors found</h2><p>Try a shorter name or another department.</p>{#if query}<button onclick={() => { query = ''; page = 1; syncUrl(); }}>Clear search</button>{/if}</div>{/each}
      {/if}
    </div>
    {#if $canAccessMemberData && !loading && !error && total > 0}
      <nav aria-label="Instructor pages" class="instructor-pagination">
        <button disabled={page <= 1} onclick={() => { page--; syncUrl(); }}>Previous</button><span>Page {page} of {Math.ceil(total / 12)}</span>
        <button disabled={nextPage === null} onclick={() => { if (nextPage) { page = nextPage; syncUrl(); } }}>Next</button>
      </nav>
    {/if}
  </section>
</main>
