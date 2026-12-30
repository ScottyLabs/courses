<script lang="ts">
  import { session } from '$lib/session';
  import '$lib/profile.css';
  const pages = [
    { href: '/profile/saved', title: 'Saved Courses', description: 'Keep courses to revisit and import browser saves into your account.' },
    { href: '/profile/current', title: 'Currently Taking', description: 'Record the courses you are taking, with their semester.' },
    { href: '/profile/completed', title: 'Courses Taken', description: 'Maintain your course history, including repeated courses.' },
    { href: '/schedules', title: 'Schedules', description: 'Build a weekly schedule or plan four years of degree requirements.' },
    { href: '/profile/friends', title: 'Friends', description: 'Manage requests, invitations, and sharing courses in common.' }
  ];
</script>
<svelte:head><title>Your profile · CMU Courses</title></svelte:head>
<section class="profile-page">
  <header class="profile-header"><h1>{$session.status === 'signed-in' ? `Welcome, ${$session.name}` : 'Your profile'}</h1><p class="profile-note">Manage your courses and choose what to share.</p></header>
  <div class="profile-content"><div class="profile-grid">{#each pages as item}<a class="profile-card p-5" href={item.href}><h2>{item.title}</h2><p class="profile-note">{item.description}</p></a>{/each}</div><p class="profile-note">Course history is self-reported and is not an official transcript or degree audit.</p></div>
</section>
