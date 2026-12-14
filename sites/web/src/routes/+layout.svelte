<script lang="ts">
	import './layout.css';
	import { page } from '$app/state';
	import { refreshSession } from '$lib/session';
	import { preloadCatalogs } from '$lib/catalog-sqlite';
	import Header from '$lib/components/Header.svelte';
	import Footer from '$lib/components/Footer.svelte';

	let { children } = $props();
    const listingPage = $derived(['/', '/courses', '/instructors'].includes(page.url.pathname));
    let chromeHidden = $state(false);
    let headerHeight = $state(88);
    let footerHeight = $state(56);

    $effect(() => {
        page.url.pathname;
        chromeHidden = false;
        if (!listingPage) return;
        let previousPageY = Math.max(0, window.scrollY);
        const positions = new WeakMap<Element, number>();
        function onScroll(event: Event) {
            const target = event.target;
            const pageScroll = !(target instanceof Element) || target === document.documentElement;
            const current = pageScroll
                ? Math.max(0, Math.min(window.scrollY, document.documentElement.scrollHeight - window.innerHeight))
                : target.scrollTop;
            const previous = pageScroll ? previousPageY : (positions.get(target) ?? 0);
            if (current < previous || (pageScroll && current === 0)) chromeHidden = false;
            else if (current > previous) chromeHidden = true;
            if (pageScroll) previousPageY = current;
            else positions.set(target, current);
        }
        document.addEventListener('scroll', onScroll, { capture: true, passive: true });
        return () => document.removeEventListener('scroll', onScroll, true);
    });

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

<div class="app-shell" class:listing-page={listingPage}
    style:--listing-header-offset={`${listingPage && !chromeHidden ? headerHeight : 0}px`}
    style:--listing-footer-offset={`${listingPage && !chromeHidden ? footerHeight : 0}px`}>
    <div class="header-frame" class:floating-header={listingPage} class:chrome-hidden={listingPage && chromeHidden}
        bind:clientHeight={headerHeight} onfocusin={() => chromeHidden = false}>
        <Header />
    </div>
    {#if listingPage}<div class="chrome-spacer" aria-hidden="true" style:height={`${headerHeight}px`}></div>{/if}
    {@render children()}
    {#if listingPage}<div class="chrome-spacer" aria-hidden="true" style:height={`${footerHeight}px`}></div>{/if}
    <div class="footer-frame" class:floating-footer={listingPage} class:chrome-hidden={listingPage && chromeHidden}
        bind:clientHeight={footerHeight} onfocusin={() => chromeHidden = false}>
        <Footer />
    </div>
</div>

<style>
    .app-shell { display: flex; flex: 1; flex-direction: column; min-width: 0; min-height: 100dvh; }
    .header-frame, .footer-frame, .chrome-spacer { flex-shrink: 0; }
    .floating-header, .floating-footer { position: fixed; inset-inline: 0; z-index: 40; transition: transform 180ms ease; }
    .floating-header { top: 0; }
    .floating-footer { bottom: 0; }
    .floating-header.chrome-hidden { transform: translateY(-100%); pointer-events: none; }
    .floating-footer.chrome-hidden { transform: translateY(100%); pointer-events: none; }
    .chrome-hidden:focus-within { transform: translateY(0); pointer-events: auto; }
    @media (prefers-reduced-motion: reduce) { .floating-header, .floating-footer { transition: none; } }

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
