<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { replaceState } from '$app/navigation';
  import { emptyFilters, readSearchUrl, writeSearchUrl } from '$lib/search';
  import { genedLabel } from '$lib/gened-labels';
  import type { CourseSummary, FilterChoices, SearchFilters, SearchSort } from '$lib/search';
  import { searchCourses, listSearchFilters } from '$lib/catalog-sqlite';
  import { loadSaved, setSaved } from '$lib/saved-courses';
  import SearchSidebar from './SearchSidebar.svelte';
  import CourseListing from './CourseListing.svelte';
  import DesignIcon from './DesignIcon.svelte';
  import { canAccessMemberData, loggedIn, session, refreshSession } from '$lib/session';
  import SignInNotice from './SignInNotice.svelte';

  let filters = $state<SearchFilters>(emptyFilters());
  let query = $state('');
  let showFilters = $state(true);
  let display = $state('all');
  let sortBy = $state<SearchSort>('relevance');
  let saved = $state<string[]>([]);
  let saving = $state<string[]>([]);
  let savedLoading = $state(true);
  let savedError = $state('');
  let saveError = $state('');
  let courses = $state<CourseSummary[]>([]);
  let choices = $state<FilterChoices>({departments: [], geneds: []});
  let choicesError = $state('');
  let loading = $state(true);
  let error = $state('');
  let pageNumber = $state(1);
  let total = $state(0);
  let nextPage = $state<number | null>(null);
  let pagerankAvailable = $state(true);
  let fceHistoryAvailable = $state(true);
  let ready = $state(false);
  let revision = $state(0);
  const memberAccessLabel = $derived($loggedIn ? 'refresh sign-in' : 'sign in');

  onMount(() => {
    function restoreUrl() {
      const state = readSearchUrl(new URLSearchParams(window.location.search));
      filters = state.filters; query = state.search; sortBy = state.sort;
      display = state.display; pageNumber = state.page;
    }
    restoreUrl();
    showFilters = window.innerWidth > 760;
    ready = true;
    window.addEventListener('popstate', restoreUrl);
    return () => window.removeEventListener('popstate', restoreUrl);
  });

  $effect(() => {
    if (!ready || $session.status === 'loading') return;
    $canAccessMemberData;
    revision;
    const controller = new AbortController();
    choicesError = '';
    void listSearchFilters(controller.signal)
      .then(value => { if (!controller.signal.aborted) choices = value; })
      .catch((issue: unknown) => { if (!controller.signal.aborted) choicesError = issue instanceof Error ? issue.message : 'Filter choices are unavailable.'; });
    return () => controller.abort();
  });

  $effect(() => {
    const current = $session;
    const member = $canAccessMemberData;
    if (!ready || current.status === 'loading') return;
    revision;
    const controller = new AbortController();
    saved = []; savedLoading = true; savedError = ''; saveError = '';
    void loadSaved(member, controller.signal)
      .then(value => { if (!controller.signal.aborted) saved = value; })
      .catch((issue: unknown) => { if (!controller.signal.aborted) savedError = issue instanceof Error ? issue.message : 'Saved courses are unavailable.'; })
      .finally(() => { if (!controller.signal.aborted) savedLoading = false; });
    return () => controller.abort();
  });

  $effect(() => {
    if ($session.status !== 'loading' && !$canAccessMemberData) {
      if (/^(fce|hours)-/.test(sortBy)) sortBy = 'relevance';
      if (filters.minFce || filters.maxFce) filters = { ...filters, minFce: '', maxFce: '' };
    }
  });

  $effect(() => {
    const current = $session;
    const member = $canAccessMemberData;
    if (!ready || current.status === 'loading') return;
    const options = {
      ...filters, search: query, sort: sortBy, page: pageNumber, pageSize: 12,
      audience: member ? 'member' as const : 'public' as const,
      ...(display === 'saved' ? {codes: [...saved]} : {}),
    };
    revision;
    const waitingForSaved = display === 'saved' && savedLoading;
    const blocked = display === 'saved' && savedError;
    const controller = new AbortController();
    courses = []; total = 0; nextPage = null; error = ''; loading = true;
    const params = writeSearchUrl({filters, search: query, sort: sortBy, display, page: pageNumber});
    untrack(() => replaceState(`${window.location.pathname}${params.size ? `?${params}` : ''}${window.location.hash}`, {}));
    if (waitingForSaved || blocked) { loading = waitingForSaved; return () => controller.abort(); }
    const timer = window.setTimeout(() => {
      void searchCourses({...options, signal: controller.signal})
        .then(result => {
          if (controller.signal.aborted) return;
          const lastPage = Math.max(1, Math.ceil(result.total / 12));
          if (pageNumber > lastPage) { pageNumber = lastPage; return; }
          courses = result.items; total = result.total; nextPage = result.nextPage;
          pagerankAvailable = result.pagerankAvailable; fceHistoryAvailable = result.fceHistoryAvailable;
        })
        .catch((issue: unknown) => { if (!controller.signal.aborted) error = issue instanceof Error ? issue.message : 'Course search is unavailable.'; })
        .finally(() => { if (!controller.signal.aborted) loading = false; });
    }, 180);
    return () => { window.clearTimeout(timer); controller.abort(); };
  });

  const selectedGened = $derived(choices.geneds.find(gened => gened.id === filters.gened));
  const chips = $derived([
    { key: 'department', label: choices.departments.find(department => department.id === filters.department)?.name || filters.department },
    { key: 'units', label: filters.minUnits && filters.minUnits === filters.maxUnits ? `${filters.minUnits} Units` : filters.minUnits || filters.maxUnits ? `${filters.minUnits || 0}-${filters.maxUnits || 'Any'} Units` : '' },
    { key: 'fce', label: $canAccessMemberData && (filters.minFce || filters.maxFce) ? `FCE ${filters.minFce || 0}-${filters.maxFce || 5}` : '' },
    { key: 'offeredIn', label: filters.offeredIn },
    { key: 'level', label: filters.level ? `${filters.level} Level` : '' },
    { key: 'gened', label: selectedGened ? genedLabel(selectedGened) : filters.gened }
  ].filter(chip => chip.label));

  function update(key: string, value: string) {
    if (['fce', 'minFce', 'maxFce', 'fceSemesters', 'fceSeasons'].includes(key) && !$canAccessMemberData) return;
    pageNumber = 1;
    if (key === 'units') filters = { ...filters, minUnits: value, maxUnits: value };
    else if (key === 'fce') filters = { ...filters, minFce: value, maxFce: '' };
    else filters = { ...filters, [key]: value };
    for (const [lower, upper] of [['minUnits', 'maxUnits'], ['minFce', 'maxFce']] as const) {
      if (filters[lower] && filters[upper] && Number(filters[lower]) > Number(filters[upper])) {
        if (key === lower) filters[upper] = value;
        else filters[lower] = value;
      }
    }
  }
  function reset() { filters = emptyFilters(); pageNumber = 1; }
  async function toggleSaved(code: string) {
    if (saving.includes(code)) return;
    const member = $canAccessMemberData;
    const shouldSave = !saved.includes(code);
    saving = [...saving, code]; saveError = '';
    try {
      await setSaved(code, shouldSave, member);
      if ($canAccessMemberData !== member) return;
      saved = shouldSave ? [...saved, code] : saved.filter(item => item !== code);
      if (display === 'saved') pageNumber = 1;
    } catch (issue) { saveError = issue instanceof Error ? issue.message : 'The course could not be saved.'; }
    finally { saving = saving.filter(item => item !== code); }
  }
</script>

<svelte:head>
  <title>Search courses · CMU Courses</title>
  <meta name="description" content="Explore Carnegie Mellon courses by name, course ID, department, and units." />
</svelte:head>

<main class="course-search">
  {#if showFilters}<SearchSidebar {filters} {choices} onfilter={update} onreset={reset} onhide={() => showFilters = false} />{/if}
  <section class="search-content" aria-label="Course search">
    <div class="search-header">
      {#if !showFilters}<button class="show-filters" onclick={() => showFilters = true}>Show filters</button>{/if}
      <form role="search" onsubmit={event => event.preventDefault()}>
        <DesignIcon name="search" size={24} />
        <input type="search" aria-label="Search courses" placeholder="Search courses by ID, description, name or keyword..." maxlength="256" bind:value={query} oninput={() => pageNumber = 1} />
      </form>
      <div class="toolbar">
        <div class="result-summary">
          <p role="status">{loading ? 'Searching...' : error ? 'Search unavailable' : `${total.toLocaleString()} ${total === 1 ? 'result' : 'results'}`}</p>
          <div class="chips" aria-label="Active filters">{#each chips as chip}<button onclick={() => update(chip.key, '')} aria-label={`Remove ${chip.label} filter`}>{chip.label}<DesignIcon name="close" size={16} /></button>{/each}</div>
        </div>
        <div class="result-controls">
          <label>Show<select aria-label="Show courses" bind:value={display} onchange={() => pageNumber = 1}>
            <option value="all">All courses</option><option value="saved">Saved courses</option>
          </select></label>
          <label>Sort by<select aria-label="Sort by" bind:value={sortBy} onchange={() => pageNumber = 1}>
            <option value="relevance">Relevance</option>
            <option value="course-id">Course ID</option>
            <option value="course-name">Course name</option>
            <option value="fce-desc" disabled={!$canAccessMemberData}>FCE: highest first{!$canAccessMemberData ? ` (${memberAccessLabel})` : ''}</option>
            <option value="fce-asc" disabled={!$canAccessMemberData}>FCE: lowest first{!$canAccessMemberData ? ` (${memberAccessLabel})` : ''}</option>
            <option value="units-asc">Units: low to high</option>
            <option value="units-desc">Units: high to low</option>
            <option value="hours-asc" disabled={!$canAccessMemberData}>Workload: low to high{!$canAccessMemberData ? ` (${memberAccessLabel})` : ''}</option>
            <option value="hours-desc" disabled={!$canAccessMemberData}>Workload: high to low{!$canAccessMemberData ? ` (${memberAccessLabel})` : ''}</option>
          </select></label>
        </div>
      </div>
      {#if !$canAccessMemberData}<div class="member-sort-notice"><SignInNotice compact message="use FCE and workload sorting" /></div>{/if}
      {#if $session.status === 'signed-in' && $session.memberAccessMessage}<p class="data-notice access-issue" role="alert">{$session.memberAccessMessage}</p>{/if}
    </div>
    <div class="results" aria-busy={loading}>
      {#if choicesError}<p class="data-notice" role="alert">{choicesError} <button onclick={() => revision++}>Retry filter choices</button></p>{/if}
      {#if savedError}<p class="data-notice" role="alert">{savedError} <button onclick={() => revision++}>Retry saved courses</button></p>{/if}
      {#if saveError}<p class="data-notice" role="alert">{saveError}</p>{/if}
      {#if loading}<p class="data-notice" role="status">Loading courses...</p>
      {:else if error}<p class="data-notice" role="alert">{error} <button onclick={() => { void refreshSession(); revision++; }}>Retry</button></p>
      {:else if !(display === 'saved' && savedError)}
        {#if !pagerankAvailable && sortBy === 'relevance'}<p class="data-notice">This catalog has no PageRank scores yet. Results use text relevance until the catalog is rebuilt.</p>{/if}
        {#if $canAccessMemberData && !fceHistoryAvailable}<p class="data-notice">FCE history is unavailable in this catalog. Stored summaries are shown for the default window; other windows need a rebuilt catalog.</p>{/if}
        {#each courses as course (course.id)}
          <CourseListing {course} saved={saved.includes(course.code)} saving={saving.includes(course.code)} ontoggle={() => { void toggleSaved(course.code); }} />
        {:else}
          <div class="empty"><h2>No courses found</h2><p>Try another keyword or reset your filters.</p><button onclick={() => { reset(); query = ''; display = 'all'; }}>Clear search and filters</button></div>
        {/each}
        {#if total > 0}
          <nav class="pagination" aria-label="Search result pages">
            <button disabled={pageNumber === 1} onclick={() => pageNumber--}>Previous</button>
            <span>Page {pageNumber} of {Math.ceil(total / 12)}</span>
            <button disabled={nextPage === null} onclick={() => { if (nextPage !== null) pageNumber = nextPage; }}>Next</button>
          </nav>
        {/if}
      {/if}
    </div>
  </section>
</main>

<style>
  .course-search { display: flex; flex: 1; min-height: 0; min-width: 0; color: var(--color-fg-black); }
  .search-content { display: flex; flex: 1; flex-direction: column; min-height: 0; min-width: 0; }
  .search-header { position: relative; min-height: 160px; flex-shrink: 0; border-bottom: 1px solid var(--color-border); background: var(--color-bg-primary); padding: 24px; }
  form { height: 42px; display: flex; align-items: center; gap: 12px; padding: 4px 16px; border-bottom: 1px solid var(--color-fg-light-gray); }
  input[type=search] { width: 100%; min-width: 0; border: 0; padding: 0; background: transparent; font-size: 18px; font-weight: 500; line-height: 24px; color: var(--color-fg-black); box-shadow: none; }
  input::placeholder { color: var(--color-fg-gray); opacity: 1; }
  form:focus-within { border-color: #0d89be; }
  .toolbar { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: start; gap: 16px 24px; margin-top: 12px; }
  .result-summary { flex: 1; min-width: 160px; padding-top: 2px; }
  .result-controls { display: flex; flex-wrap: wrap; gap: 16px; }
  .member-sort-notice { margin-top: 12px; }
  .result-controls label { display: flex; flex-direction: column; gap: 6px; color: var(--color-fg-black); font-size: 12px; line-height: 16px; font-weight: 600; }
  .toolbar p { color: var(--color-fg-gray); font-size: 14px; font-weight: 600; line-height: 20px; }
  select { width: 184px; height: 36px; padding: 6px 34px 6px 12px; border: 1px solid var(--color-fg-light-gray); border-radius: 8px; color: var(--color-fg-black); background: white url('/design/search/chevron-down.svg') no-repeat right 10px center / 20px; font-size: 14px; font-weight: 400; cursor: pointer; }
  select:focus-visible { outline: 2px solid #0d89be; outline-offset: 2px; }
  .chips { display: flex; flex-wrap: wrap; gap: 8px; margin-top: 10px; }
  .chips button { display: flex; align-items: center; gap: 4px; min-height: 25px; max-width: 100%; text-align: left; padding: 4px 8px; border: 1px solid #d6d6d6; border-radius: 4px; font-size: 12px; font-weight: 500; color: #1e1e1e; cursor: pointer; }
  .results { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 16px; padding: 24px; background: var(--color-bg-secondary); }
  .results::-webkit-scrollbar { width: 4px; }
  .results::-webkit-scrollbar-thumb { border-radius: 32px; background: #808080; }
  .data-notice { font-size: 12px; line-height: 18px; color: var(--color-fg-gray); }
  .data-notice button { text-decoration: underline; cursor: pointer; }
  .access-issue { margin-top: 8px; }
  .empty { padding: 48px 24px; text-align: center; }
  .empty h2 { font-size: 20px; font-weight: 500; }
  .empty p { margin: 12px 0 24px; color: var(--color-fg-gray); }
  .empty button, .show-filters { padding: 8px 16px; border: 1px solid var(--color-fg-light-gray); border-radius: 100px; font-size: 14px; cursor: pointer; }
  .pagination { display: flex; justify-content: center; align-items: center; gap: 16px; font-size: 13px; }
  .pagination button { padding: 8px 14px; border: 1px solid var(--color-fg-light-gray); border-radius: 8px; cursor: pointer; }
  .pagination button:disabled { opacity: .4; cursor: default; }
  .show-filters { margin-bottom: 16px; }
  .search-header:has(.show-filters) { height: auto; min-height: 160px; }
  @media (min-width: 761px) {
    :global(body:has(.course-search)) { height: 100dvh; overflow: hidden; }
    :global(body:has(.course-search) > header), :global(body:has(.course-search) > footer) { flex-shrink: 0; }
  }
  @media (max-width: 760px) {
    .course-search { flex-direction: column; }
    .search-header { height: auto; min-height: 170px; padding: 20px 16px; }
    form { padding-inline: 4px; gap: 8px; }
    input[type=search] { font-size: 16px; }
    .result-summary { flex-basis: 100%; }
    .result-controls { display: grid; grid-template-columns: repeat(2,minmax(0,1fr)); width: 100%; gap: 12px; }
    select { width: 100%; min-width: 0; font-size: 12px; }
    .chips { margin-top: 8px; padding-right: 0; }
    .results { padding: 20px 16px; gap: 16px; overflow: visible; }
  }
</style>
