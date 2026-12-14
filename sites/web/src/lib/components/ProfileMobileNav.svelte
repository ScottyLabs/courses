<script lang="ts">
  import { page } from '$app/state';
  import { BookmarkPlus, Calendar, Check, CalendarPlus, Users, ChevronDown } from '@lucide/svelte';
  let { position }: { position: 'before' | 'after' } = $props();
  const items = [
    { href: '/profile/saved', label: 'Saved Courses', icon: BookmarkPlus },
    { href: '/profile/current', label: 'Currently Taking', icon: Calendar },
    { href: '/profile/completed', label: 'Courses Taken', icon: Check },
    { href: '/schedules', label: 'Schedule', icon: CalendarPlus },
    { href: '/profile/friends', label: 'Friends', icon: Users }
  ];
  const selected = $derived(items.findIndex(item => item.href === page.url.pathname));
</script>
{#if selected >= 0}
  <nav class="mobile-profile" aria-label={`${position === 'before' ? 'Previous' : 'More'} profile pages`}>
    {#each items.filter((_, i) => position === 'before' ? i < selected : i > selected) as item}<a href={item.href}><item.icon size={20} /><span>{item.label}</span><ChevronDown size={20} /></a>{/each}
  </nav>
{/if}
<style>
  .mobile-profile { display: none; }
  @media (max-width: 767px) {
    .mobile-profile { display: block; color: var(--color-fg-black); }
    a { display: flex; align-items: center; gap: 12px; min-height: 64px; padding: 16px 24px; border-bottom: 1px solid var(--color-border); }
    span { flex: 1; }
    a:focus-visible { outline: 2px solid var(--color-brand); outline-offset: -3px; }
  }
</style>
