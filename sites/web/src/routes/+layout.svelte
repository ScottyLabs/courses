<script lang="ts">
	import './layout.css';
	import { refreshSession } from '$lib/session';
	import { preloadCatalogs } from '$lib/catalog-sqlite';
	import Header from '$lib/components/Header.svelte';
	import Footer from '$lib/components/Footer.svelte';

	let { children } = $props();

	$effect(() => {
		const disposeCatalogs = preloadCatalogs();
		void refreshSession();
		function recheckOnReturn() {
			if (document.visibilityState === 'visible') void refreshSession();
		}
		window.addEventListener('pageshow', recheckOnReturn);
		window.addEventListener('focus', recheckOnReturn);
		document.addEventListener('visibilitychange', recheckOnReturn);
		return () => {
			disposeCatalogs();
			window.removeEventListener('pageshow', recheckOnReturn);
			window.removeEventListener('focus', recheckOnReturn);
			document.removeEventListener('visibilitychange', recheckOnReturn);
		};
	});
</script>

<svelte:head>
	<link rel="preconnect" href="https://fonts.googleapis.com" />
	<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous" />
	<link
		href="https://fonts.googleapis.com/css2?family=Inter:ital,opsz,wght@0,14..32,100..900;1,14..32,100..900&display=swap"
		rel="stylesheet"
	/>
</svelte:head>

<Header />
{@render children()}
<Footer />

<style>
	:global(body) {
		margin: 0;
		padding: 0;

		min-height: 100dvh;
		min-width: 0;
		display: flex;
		flex-direction: column;

		font-family: 'Inter', sans-serif;
	}
</style>
