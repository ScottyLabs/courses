<script>
	import { Sun, Moon } from '@lucide/svelte';

	let dark = $state(false);

	function toggle() {
		dark = !dark;
		document.documentElement.classList.toggle('dark', dark);
	}
</script>

<button
	type="button"
	onclick={toggle}
	class="theme-toggle"
	aria-label="Toggle theme"
	aria-pressed={dark}
	title={dark ? 'Switch to light mode' : 'Switch to dark mode'}
>
	{#if dark}<Moon size={18} strokeWidth={1.5} aria-hidden="true" />{:else}<Sun size={18} strokeWidth={1.5} aria-hidden="true" />{/if}
</button>

<style>
  .theme-toggle { display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; width: 36px; height: 36px; border: 1px solid var(--color-fg-light-gray); border-radius: 100px; background: transparent; color: var(--color-fg-black); cursor: pointer; transition: border-color 150ms, background-color 150ms; }
  .theme-toggle:hover { border-color: var(--color-fg-black); background: var(--color-bg-primary); }
  .theme-toggle:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (pointer: coarse) { .theme-toggle { width: 44px; height: 44px; } }
  @media (prefers-reduced-motion: reduce) { .theme-toggle { transition: none; } }
</style>
