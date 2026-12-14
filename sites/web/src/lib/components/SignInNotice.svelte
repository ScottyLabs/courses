<script lang="ts">
  import { page } from '$app/state';
  import { LockKeyhole } from '@lucide/svelte';
  import { session, refreshSession } from '$lib/session';
  let { message, compact = false }: { message: string; compact?: boolean } = $props();
</script>

<p class="sign-in-notice" class:compact>
  <LockKeyhole size={16} strokeWidth={1.5} aria-hidden="true" />
  {#if $session.status === 'signed-in'}
    <span>Refresh your CMU sign-in to {message}. <button onclick={refreshSession}>Recheck sign-in</button></span>
  {:else}
    <span><a href={`/auth/login?${new URLSearchParams({ return_to: page.url.pathname + page.url.search })}`} data-sveltekit-reload>Sign in with CMU</a> to {message}.</span>
  {/if}
</p>

<style>
  .sign-in-notice { display: flex; align-items: start; gap: 8px; margin: 10px 0 0; padding: 12px; border: 1px solid var(--color-border); border-radius: 8px; background: var(--color-bg-secondary); color: var(--color-fg-gray); font-size: 12px; font-weight: 400; line-height: 18px; }
  .sign-in-notice :global(svg) { flex-shrink: 0; margin-top: 1px; }
  a, button { color: var(--color-fg-black); font-weight: 600; text-decoration: underline; text-underline-offset: 3px; cursor: pointer; }
  a:hover, button:hover { color: #0d89be; }
  a:focus-visible, button:focus-visible { outline: 2px solid #0d89be; outline-offset: 3px; border-radius: 2px; }
  .compact { padding: 0; margin: 0; border: 0; background: transparent; }
</style>
