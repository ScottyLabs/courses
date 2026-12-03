<script lang="ts">
  import { canAccessMemberData, session } from '$lib/session';
  import { listInstructors } from '$lib/catalog-sqlite';
  import type { CatalogInstructor } from '$lib/catalog-reader';
  import SignInNotice from '$lib/components/SignInNotice.svelte';
  let query = $state('');
  let page = $state(1);
  let items = $state<CatalogInstructor[]>([]);
  let nextPage = $state<number | null>(null);
  let loading = $state(false);
  let error = $state('');
  let revision = $state(0);
  $effect(() => {
    $session;
    const member = $canAccessMemberData;
    const search = query;
    const currentPage = page;
    revision;
    items = []; error = ''; nextPage = null;
    if (!member) { loading = false; return; }
    const controller = new AbortController();
    loading = true;
    const timer = setTimeout(() => {
      void listInstructors({ search, page: currentPage, pageSize: 25, signal: controller.signal })
        .then(result => { if (!controller.signal.aborted) { items = result.items; nextPage = result.nextPage; } })
        .catch((reason: unknown) => { if (!controller.signal.aborted) error = reason instanceof Error ? reason.message : 'Instructor data is unavailable.'; })
        .finally(() => { if (!controller.signal.aborted) loading = false; });
    }, 200);
    return () => { clearTimeout(timer); controller.abort(); };
  });
</script>

<svelte:head><title>Instructors · CMU Courses</title></svelte:head>

<main class="flex-1 bg-bg-secondary px-5 py-12 text-fg-black md:px-8">
  <section class="mx-auto max-w-2xl rounded-[10px] border border-border bg-bg-primary p-6 md:p-8">
    <h1 class="text-xl font-medium">Instructors</h1>
    {#if $canAccessMemberData}
      <label class="mt-5 flex flex-col gap-2 text-sm">Search instructors
        <input type="search" bind:value={query} oninput={() => page = 1} placeholder="Search by name or department" class="rounded-lg border border-fg-light-gray px-4 py-2" />
      </label>
      {#if loading}<p class="mt-5 text-sm text-fg-gray" role="status">Loading instructors...</p>
      {:else if error}<p class="mt-5 text-sm text-fg-gray" role="alert">{error} <button class="cursor-pointer underline" onclick={() => revision++}>Retry</button></p>
      {:else}
        <ul class="mt-5 divide-y divide-border">{#each items as instructor (instructor.id)}<li class="py-4"><p class="font-medium">{instructor.name}</p><p class="text-sm text-fg-gray">{instructor.department || 'Department not listed'}</p></li>{:else}<li class="py-4 text-sm text-fg-gray">No instructors found.</li>{/each}</ul>
        <nav aria-label="Instructor pages" class="mt-4 flex items-center justify-between text-sm">
          <button disabled={page <= 1} class="cursor-pointer rounded-full border border-fg-light-gray px-4 py-2 disabled:cursor-default disabled:opacity-40" onclick={() => page--}>Previous</button>
          <span>Page {page}</span>
          <button disabled={nextPage === null} class="cursor-pointer rounded-full border border-fg-light-gray px-4 py-2 disabled:cursor-default disabled:opacity-40" onclick={() => { if (nextPage) page = nextPage; }}>Next</button>
        </nav>
      {/if}
    {:else}
      <SignInNotice message="search instructors and view instructor details, FCE ratings, and class locations" />
    {/if}
  </section>
</main>
