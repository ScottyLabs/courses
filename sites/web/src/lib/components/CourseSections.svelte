<script lang="ts">
  import { getCourseOffering } from '$lib/catalog-sqlite';
  import { fetchCourseOffering, termLabel, offeringInstructors } from '$lib/course-offerings';
  import type { CourseOffering, OfferingInstructor } from '$lib/course-offerings';
  import { canAccessMemberData, session } from '$lib/session';

  let { code, terms, open, oninstructors }: { code: string; terms: string[]; open: boolean; oninstructors?: (items: OfferingInstructor[], loading: boolean, error: string) => void } = $props();
  let offerings = $state<CourseOffering[]>([]);
  let loading = $state(false);
  let error = $state('');
  let revision = $state(0);
  const panelId = $derived(`sections-${code}`);
  const shouldLoad = $derived(open || $canAccessMemberData);

  $effect(() => {
    $session;
    const member = $canAccessMemberData;
    const courseCode = code;
    const activeTerms = [...terms];
    revision;
    offerings = []; error = ''; loading = false;
    if (!shouldLoad || !activeTerms.length) return;
    const controller = new AbortController();
    loading = true;
    void Promise.all(activeTerms.map(async term => {
      const local = await getCourseOffering({ code: courseCode, term, audience: member ? 'member' : 'public', signal: controller.signal });
      return local ?? await fetchCourseOffering(courseCode, term, member, controller.signal);
    })).then(result => { if (!controller.signal.aborted) offerings = result; })
      .catch((issue: unknown) => { if (!controller.signal.aborted) error = issue instanceof Error ? issue.message : 'Sections are unavailable.'; })
      .finally(() => { if (!controller.signal.aborted) loading = false; });
    return () => controller.abort();
  });

  $effect(() => {
    oninstructors?.($canAccessMemberData ? offeringInstructors(offerings) : [], loading, error);
  });

</script>

{#if open}
  <section id={panelId} class="section-panel" aria-label={`Sections for ${code}`} aria-busy={loading}>
    {#if loading}<p role="status">Loading sections...</p>
    {:else if error}<p role="alert">{error} <button class="retry" onclick={() => revision++}>Retry</button></p>
    {:else if !terms.length}<p>Select a semester to view its sections.</p>
    {:else}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to focus this horizontally scrollable table.) -->
      <div class="table-scroll" tabindex="0" role="region" aria-label={`Semester section table for ${code}`}>
        <table>
          <thead><tr><th>Semester</th><th>Section</th><th>Meetings</th>{#if $canAccessMemberData}<th>Instructor</th><th>Location</th>{/if}</tr></thead>
          <tbody>
            {#each offerings as offering (offering.term)}
              {#each offering.sections as section, index (`${section.id}-${index}`)}
                <tr><td>{termLabel(offering.term)}</td><td><strong>{section.label}</strong>{#if section.kind}<small>{section.kind}</small>{/if}</td>
                  <td>{#each section.meetings as meeting}<div>{meeting.days.join('') || 'Days TBA'} {meeting.startsAt && meeting.endsAt ? `${meeting.startsAt}-${meeting.endsAt}` : 'Time TBA'}</div>{:else}TBA{/each}</td>
                  {#if $canAccessMemberData}<td>{#each section.instructors as instructor, index}{#if index > 0}, {/if}<a class="instructor-link" href={`/instructors?${new URLSearchParams({ q: instructor })}`}>{instructor}</a>{:else}Not listed{/each}</td><td>{#each section.meetings as meeting}<div>{meeting.location || 'TBA'}</div>{:else}TBA{/each}</td>{/if}
                </tr>
              {:else}<tr><td>{termLabel(offering.term)}</td><td colspan={$canAccessMemberData ? 4 : 2}>No section details available for this offering.</td></tr>{/each}
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </section>
{/if}

<style>
  .instructor-link { text-decoration: underline; text-underline-offset: 3px; }
  .instructor-link:hover { color: var(--color-brand); }
  .instructor-link:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
  small { display: block; color: var(--color-fg-gray); font-size: 11px; line-height: 16px; font-weight: 400; }
  .section-panel { margin-top: 12px; padding: 12px; border-radius: 5px; background: var(--color-bg-secondary); font-size: 12px; line-height: 20px; }
  .table-scroll { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; text-align: left; white-space: nowrap; }
  th { font-weight: 600; }
  th, td { padding: 4px 16px 4px 0; vertical-align: top; }
  td:last-child, th:last-child { padding-right: 0; }
  tbody tr + tr { border-top: 1px solid var(--color-border); }
  .retry { text-decoration: underline; cursor: pointer; }
  button:focus-visible, .table-scroll:focus-visible { outline: 2px solid var(--color-brand); outline-offset: 3px; }
</style>
