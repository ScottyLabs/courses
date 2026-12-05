<script lang="ts">
  import { onMount } from 'svelte';
  import { Sun, Moon } from '@lucide/svelte';
  let dark = $state(false);
  function readTheme() {
    dark = document.documentElement.classList.contains('dark');
  }
  onMount(() => {
    readTheme();
    function sync(event: StorageEvent) {
      if (event.key !== 'cmucourses-theme' || (event.newValue !== 'light' && event.newValue !== 'dark')) return;
      dark = event.newValue === 'dark';
      document.documentElement.classList.toggle('dark', dark);
    }
    window.addEventListener('storage', sync);
    return () => window.removeEventListener('storage', sync);
  });
  function toggle() {
    dark = !document.documentElement.classList.contains('dark');
    document.documentElement.classList.toggle('dark', dark);
    try { localStorage.setItem('cmucourses-theme', dark ? 'dark' : 'light'); } catch { /* Keep the selection for this visit when storage is unavailable. */ }
  }
</script>

<button type="button" class="theme-toggle" onclick={toggle} aria-label={dark ? 'Switch to light theme' : 'Switch to dark theme'} title={dark ? 'Switch to light theme' : 'Switch to dark theme'}>
  {#if dark}<Sun size={18} aria-hidden="true" />{:else}<Moon size={18} aria-hidden="true" />{/if}
</button>

<style>
  .theme-toggle { display: inline-flex; align-items: center; justify-content: center; flex-shrink: 0; width: 36px; height: 36px; border: 1px solid var(--color-fg-light-gray); border-radius: 50%; background: var(--color-bg-primary); color: var(--color-fg-black); cursor: pointer; }
  .theme-toggle:hover { border-color: var(--color-fg-black); }
  .theme-toggle:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  @media (pointer: coarse) { .theme-toggle { width: 44px; height: 44px; } }
</style>
