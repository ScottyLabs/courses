<script lang="ts">
	import { page } from '$app/state';
	import ProfileSidebar from '$lib/components/ProfileSidebar.svelte';
	import { loggedIn } from '$lib/session';
	import SignInNotice from '$lib/components/SignInNotice.svelte';

	let { children } = $props();
</script>

<main class="flex flex-1 flex-col">
	<div class="flex min-w-0 flex-1 flex-col md:flex-row">
		{#if $loggedIn || page.url.pathname === '/profile/saved'}
			<ProfileSidebar />
			{@render children()}
		{:else}
			<section class="mx-auto my-12 w-full max-w-xl px-5 text-fg-black">
				<h1 class="text-xl font-medium">Your profile</h1>
				<SignInNotice message="view course history, friends, and finals" />
			</section>
		{/if}
	</div>
</main>
