<script lang="ts">
	import { page } from '$app/state';
	import ProfileMobileNav from '$lib/components/ProfileMobileNav.svelte';
	import ProfileSidebar from '$lib/components/ProfileSidebar.svelte';
	import { loggedIn, session, refreshSession } from '$lib/session';
	import SignInNotice from '$lib/components/SignInNotice.svelte';

	let { children } = $props();
</script>

<svelte:head>{#if !$loggedIn && page.url.pathname !== "/profile/saved"}<title>Your profile · CMU Courses</title>{/if}</svelte:head>

<main class="flex flex-1 flex-col">
	<div class="flex min-w-0 flex-1 flex-col md:flex-row">
		{#if $session.status === 'loading'}
            <p class="p-8 text-fg-black" role="status">Checking your session...</p>
        {:else if $session.status === 'unavailable'}
            <section class="p-8 text-fg-black"><h1>Your profile</h1><p role="alert">Your sign-in status could not be checked.</p><button onclick={refreshSession}>Retry sign-in status</button></section>
        {:else if $loggedIn || page.url.pathname === '/profile/saved' || page.url.pathname === '/profile'}
			<div class="hidden md:flex"><ProfileSidebar /></div>
            <ProfileMobileNav position="before" />
			{@render children()}
            <ProfileMobileNav position="after" />
		{:else}
			<section class="mx-auto my-12 w-full max-w-xl px-5 text-fg-black">
				<h1 class="text-xl font-medium">Your profile</h1>
				<SignInNotice message="view course history and friends" />
			</section>
		{/if}
	</div>
</main>
