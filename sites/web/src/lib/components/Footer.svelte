<script>
	import { GitBranch } from '@lucide/svelte';
	import { page } from '$app/state';
	const searchPage = $derived(page.url.pathname === '/' || page.url.pathname === '/courses');
</script>

<footer
	class:search-page={searchPage}
	class="flex min-h-14 flex-wrap items-center justify-between gap-2 border-t-1 border-border bg-bg-secondary px-5 py-2 md:px-8"
>
	<div class="text-normal flex flex-col text-sm text-fg-gray">
		<p class="credit">Designed, developed and maintained with {#if searchPage}<img src="/design/search/heart.png" alt="love" width="20" height="23" />{:else}❤️{/if} by ScottyLabs.</p>
	</div>
	<a
		href="https://git.cmu.dev/ScottyLabs/courses"
		target="_blank"
		rel="noopener noreferrer"
		aria-label="View CMU Courses repository"
		class="flex cursor-pointer items-center gap-2 text-sm text-fg-gray transition-colors duration-200 hover:text-fg-black hover:underline"
	>
		<GitBranch class="size-4" aria-hidden="true" />
		<span>View source</span>
	</a>
</footer>

<style>
  .credit { display: flex; align-items: center; gap: 4px; }
  .credit img { display: inline-block; object-fit: cover; }
  .search-page { min-height: 56px; padding-inline: 34px; }
  @media (max-width: 760px) { .search-page { padding-inline: 20px; } .credit { display: block; } .credit img { vertical-align: middle; } }
</style>
