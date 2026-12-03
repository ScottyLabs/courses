<script lang="ts">
  import { emptyFilters, previewCourses } from '$lib/search-preview';
  import type { PreviewCourse, SearchFilters } from '$lib/search-preview';
  import { loadCourseDetails } from '$lib/course-details';
  import SearchSidebar from './SearchSidebar.svelte';
  import CourseListing from './CourseListing.svelte';
  import DesignIcon from './DesignIcon.svelte';
  import { canAccessMemberData, loggedIn, session, refreshSession } from '$lib/session';
  import SignInNotice from './SignInNotice.svelte';

  let filters = $state<SearchFilters>({ ...emptyFilters(), department: 'Dietrich', minUnits: '12', maxUnits: '12' });
  let query = $state('');
  let showFilters = $state(true);
  let display = $state('all');
  let sortBy = $state('relevance');
  let saved = $state<string[]>([]);
  let changed = $state(false);
  let details = $state<Record<string, Omit<PreviewCourse, 'id'>>>({});
  let detailsLoading = $state(false);
  let detailsError = $state('');
  let detailsRevision = $state(0);
  const memberAccessLabel = $derived($loggedIn ? 'refresh sign-in' : 'sign in');

  $effect(() => {
    const current = $session;
    const member = $canAccessMemberData;
    detailsRevision;
    details = {};
    detailsError = '';
    if (current.status === 'loading') return;
    const controller = new AbortController();
    detailsLoading = true;
    void Promise.all([...new Set(previewCourses.map(course => course.code))].map(async code => [code, await loadCourseDetails(code, member, controller.signal)] as const))
      .then(entries => { if (!controller.signal.aborted) details = Object.fromEntries(entries); })
      .catch((error: unknown) => { if (!controller.signal.aborted) detailsError = error instanceof Error ? error.message : 'Course details are unavailable.'; })
      .finally(() => { if (!controller.signal.aborted) detailsLoading = false; });
    return () => controller.abort();
  });

  $effect(() => { showFilters = window.innerWidth > 760; });
  $effect(() => {
    if (!$canAccessMemberData) {
      if (/^(fce|hours)-/.test(sortBy)) sortBy = 'relevance';
      if (filters.minFce || filters.maxFce) filters = { ...filters, minFce: '', maxFce: '' };
    }
  });

  const courses = $derived(previewCourses.map(course => ({ ...course, ...details[course.code] })).filter(course => {
    const matchesQuery = `${course.code} ${course.code.replace('-', '')} ${course.name} ${course.description} ${course.department}`.toLowerCase().includes(query.trim().toLowerCase());
    return matchesQuery && (display !== 'saved' || saved.includes(course.id))
      && (!filters.minUnits || course.units >= Number(filters.minUnits))
      && (!filters.maxUnits || course.units <= Number(filters.maxUnits))
      && (!filters.department || filters.department === 'Dietrich' || filters.department === course.department)
      && (!filters.level || Math.floor(Number(course.code.split('-')[1]) / 100) * 100 === Number(filters.level))
      && (!filters.offeredIn || course.offeredTerms.some(term => term.startsWith({ fall: 'F', spring: 'S', summer: 'M' }[filters.offeredIn] || '')))
      && (!filters.gened || filters.gened === 'SCS:Department');
  }));
  const count = $derived(!changed && !query.trim() && display === 'all' ? '7927' : String(courses.length));
  const chips = $derived([
    { key: 'department', label: filters.department },
    { key: 'units', label: filters.minUnits && filters.minUnits === filters.maxUnits ? `${filters.minUnits} Units` : filters.minUnits || filters.maxUnits ? `${filters.minUnits || 0}-${filters.maxUnits || 24} Units` : '' },
    { key: 'fce', label: $canAccessMemberData && (filters.minFce || filters.maxFce) ? `FCE ${filters.minFce || 0}-${filters.maxFce || 5}` : '' },
    { key: 'offeredIn', label: filters.offeredIn },
    { key: 'level', label: filters.level ? `${filters.level} Level` : '' },
    { key: 'gened', label: filters.gened.split(':').slice(1).join(':') }
  ].filter(chip => chip.label));

  function update(key: string, value: string) {
    if (['fce', 'minFce', 'maxFce'].includes(key) && !$canAccessMemberData) return;
    if (!['fce', 'minFce', 'maxFce'].includes(key)) changed = true;
    if (key === 'units') filters = { ...filters, minUnits: value, maxUnits: value };
    else if (key === 'fce') filters = { ...filters, minFce: value, maxFce: '' };
    else filters = { ...filters, [key]: value };
    if (Number(filters.minUnits) > Number(filters.maxUnits || 24)) {
      if (key === 'minUnits') filters.maxUnits = value;
      else filters.minUnits = value;
    }
  }
  function reset() { filters = emptyFilters(); changed = true; }
</script>

<svelte:head>
  <title>Search courses · CMU Courses</title>
  <meta name="description" content="Explore Carnegie Mellon courses by name, course ID, department, and units." />
</svelte:head>

<main class="course-search">
  {#if showFilters}<SearchSidebar {filters} onfilter={update} onreset={reset} onhide={() => showFilters = false} />{/if}
  <section class="search-content" aria-label="Course search">
    <div class="search-header">
      {#if !showFilters}<button class="show-filters" onclick={() => showFilters = true}>Show filters</button>{/if}
      <form role="search" onsubmit={event => event.preventDefault()}>
        <DesignIcon name="search" size={24} />
        <input type="search" aria-label="Search courses" placeholder="Search courses by ID, description, name or keyword..." bind:value={query} />
      </form>
      <div class="toolbar">
        <div class="result-summary">
          <p role="status">{count} {count === '1' ? 'result' : 'results'}</p>
          <div class="chips" aria-label="Active filters">{#each chips as chip}<button onclick={() => update(chip.key, '')} aria-label={`Remove ${chip.label} filter`}>{chip.label}<DesignIcon name="close" size={16} /></button>{/each}</div>
        </div>
        <div class="result-controls">
          <label>Show<select aria-label="Show courses" bind:value={display}>
            <option value="all">All courses</option><option value="saved">Saved courses</option>
          </select></label>
          <label>Sort by<select aria-label="Sort by" bind:value={sortBy}>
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
    <div class="results">
      {#if detailsLoading}<p class="data-notice" role="status">Loading {$canAccessMemberData ? 'member' : 'course'} details...</p>{/if}
      {#if detailsError}<p class="data-notice" role="alert">{detailsError} <button onclick={() => { void refreshSession(); detailsRevision++; }}>Retry</button></p>{/if}
      {#each courses as course (course.id)}
        <CourseListing {course} loading={detailsLoading} saved={saved.includes(course.id)} ontoggle={() => { saved = saved.includes(course.id) ? saved.filter(id => id !== course.id) : [...saved, course.id]; }} />
      {:else}
        <div class="empty"><h2>No courses found</h2><p>Try another keyword or reset your filters.</p><button onclick={() => { reset(); query = ''; display = 'all'; }}>Clear search and filters</button></div>
      {/each}
    </div>
  </section>
</main>

<style>
  .course-search { display: flex; flex: 1; min-height: 0; min-width: 0; color: var(--color-fg-black); }
  .search-content { display: flex; flex: 1; flex-direction: column; min-height: 0; min-width: 0; }
  .search-header { position: relative; min-height: 189px; flex-shrink: 0; border-bottom: 1px solid var(--color-border); background: var(--color-bg-primary); padding: 34px 32px; }
  form { height: 50px; display: flex; align-items: center; gap: 12px; padding: 4px 16px; border-bottom: 1px solid var(--color-fg-light-gray); }
  input[type=search] { width: 100%; min-width: 0; border: 0; padding: 0; background: transparent; font-size: 20px; font-weight: 500; line-height: 28px; color: var(--color-fg-black); box-shadow: none; }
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
  .chips button { display: flex; align-items: center; gap: 4px; height: 25px; padding: 4px 8px; border: 1px solid #d6d6d6; border-radius: 4px; font-size: 12px; font-weight: 500; color: #1e1e1e; cursor: pointer; }
  .results { flex: 1; min-height: 0; overflow-y: auto; display: flex; flex-direction: column; gap: 24px; padding: 32px 25px 32px 30px; background: var(--color-bg-secondary); }
  .results::-webkit-scrollbar { width: 4px; }
  .results::-webkit-scrollbar-thumb { border-radius: 32px; background: #808080; }
  .data-notice { font-size: 12px; line-height: 18px; color: var(--color-fg-gray); }
  .data-notice button { text-decoration: underline; cursor: pointer; }
  .access-issue { margin-top: 8px; }
  .empty { padding: 48px 24px; text-align: center; }
  .empty h2 { font-size: 20px; font-weight: 500; }
  .empty p { margin: 12px 0 24px; color: var(--color-fg-gray); }
  .empty button, .show-filters { padding: 8px 16px; border: 1px solid var(--color-fg-light-gray); border-radius: 100px; font-size: 14px; cursor: pointer; }
  .show-filters { margin-bottom: 16px; }
  .search-header:has(.show-filters) { height: auto; min-height: 189px; }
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
