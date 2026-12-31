<script lang="ts">
  import { beforeNavigate, replaceState } from '$app/navigation';
  import { page } from '$app/state';
  import { Plus, ArrowLeft, ArrowRightLeft } from '@lucide/svelte';
  import { session, loggedIn, refreshSession } from '$lib/session';
  import { jsonBody, personal, PersonalApiError } from '$lib/profile';
  import { termLabel } from '$lib/course-offerings';
  import { queryCatalog } from '$lib/catalog-sqlite';
  import type { Schedule } from '$lib/schedules';
  import SignInNotice from '$lib/components/SignInNotice.svelte';
  import ProfileCoursePicker from '$lib/components/ProfileCoursePicker.svelte';
  import PlanRequirements from '$lib/components/PlanRequirements.svelte';
  import {
    copyPlan, emptyPlan, academicYear, shortTerm, planTerms, uniqueEntries, placeCourses, totalUnits, warnings,
    type CatalogCourse, type Entry, type DegreePlan,
  } from '$lib/degree-plan';
  import '$lib/profile.css';

  type RecordCourse = { code: string; term_id: string; units: number; name: string };
  const today = new Date();
  const year = today.getFullYear() - Number(today.getMonth() < 7);
  const account = $derived($session.status === 'signed-in' ? $session.name : '');
  let plans = $state.raw<DegreePlan[]>([]);
  let selectedId = $state('');
  const plan = $derived(plans.find(item => item.id === selectedId) ?? plans[0]);
  let manager: HTMLDialogElement;
  let action = $state<'New' | 'Duplicate' | 'Rename' | 'Delete'>('New');
  let name = $state('');
  let history = $state.raw<Entry[]>([]);
  let saved = $state.raw<RecordCourse[]>([]);
  let schedules = $state.raw<Schedule[]>([]);
  let catalog = $state.raw(new Map<string, CatalogCourse>());
  let saving = $state(false);
  let error = $state('');
  let saveError = $state('');
  let catalogError = $state(false);
  let retry = $state(0);
  let catalogRetry = $state(0);
  let summers = $state(false);
  let request: AbortController;
  let dialog: HTMLDialogElement;
  let pickerInstance = $state(0);
  let destination = $state('');
  let course = $state('');
  let editing = $state('');
  let suggestion = $state('');
  let notice = $state('');
  const terms = $derived(planTerms(plan?.start ?? year));
  const nextTerm = $derived(terms.find(term => {
    const season = term[0];
    const calendarYear = academicYear(term) + Number(season !== 'F');
    const month = season === 'F' ? 7 : season === 'S' ? 0 : 4;
    return season !== 'M' && new Date(calendarYear, month) >= today;
  }) ?? terms.at(-2)!);
  const entries = $derived(uniqueEntries([...history, ...(plan?.courses ?? []).map(item => ({
    ...item, status: 'planned' as const, units: catalog.get(item.code)?.units ?? 0,
  }))]));
  const completed = $derived(entries.filter(entry => entry.status === 'taken'));
  const outside = $derived(entries.filter(entry => !terms.includes(entry.term)));
  const missing = $derived(entries.filter(entry => !entry.units));
  const total = $derived(totalUnits(entries));
  const showSummer = $derived(summers || entries.some(item => terms.includes(item.term) && item.term.startsWith('M')));
  const profile = (status: Entry['status'], courses: RecordCourse[]) =>
    courses.map(row => ({term: shortTerm(row.term_id), code: row.code, units: row.units, status}));

  $effect(() => {
    const owner = account;
    retry;
    plans = []; selectedId = ''; error = ''; saveError = ''; saving = false;
    history = []; schedules = []; saved = []; notice = '';
    dialog?.close(); manager?.close();
    if (!owner) return;
    request = new AbortController();
    const signal = request.signal;
    void Promise.all([
      personal<DegreePlan[]>('/api/degree-plans', {signal}),
      personal<RecordCourse[]>('/api/profile/courses?status=taken', {signal}),
      personal<RecordCourse[]>('/api/profile/courses?status=taking', {signal}),
      personal<RecordCourse[]>('/api/profile/courses?status=saved', {signal}),
      personal<Schedule[]>('/api/schedules', {signal}),
    ]).then(([existing, taken, taking, stars, list]) => {
      if (signal.aborted) return;
      history = [...profile('taken', taken), ...profile('taking', taking)];
      schedules = list;
      saved = stars;
      const start = Math.max(year - 3, Math.min(year, ...history.map(item => academicYear(item.term))));
      plans = existing.length ? existing : [emptyPlan(start)];
      const requested = new URL(window.location.href).searchParams.get('plan');
      choose(plans.find(item => item.id === requested) ?? plans[0]!);
    }).catch(issue => { if (!signal.aborted) error = issue.message || 'Your degree plan could not load.'; });
    return () => request.abort();
  });

  const codes = $derived(entries.map(item => item.code).join(','));
  $effect(() => {
    catalogRetry;
    const selected = codes;
    let cancelled = false;
    catalogError = false;
    if (!selected) { catalog = new Map(); return; }
    void queryCatalog(`SELECT code, name, units,
      json_extract(payload_json, '$.offered_terms') AS offered,
      json_extract(payload_json, '$.prerequisites') AS prerequisites,
      json_extract(payload_json, '$.prerequisite_tree') AS tree
      FROM catalog_courses WHERE term_id = '' AND code IN (SELECT value FROM json_each(?))`,
      [JSON.stringify(selected.split(','))])
      .then(rows => {
        if (cancelled) return;
        const records = rows as {code: string; name: string; units: number; offered: string; prerequisites: string; tree: string}[];
        catalog = new Map(records.map(row => [row.code, {...row, offered: JSON.parse(row.offered || '[]'), tree: JSON.parse(row.tree || 'null')}]));
      })
      .catch(() => { if (!cancelled) catalogError = true; });
    return () => { cancelled = true; };
  });

  beforeNavigate(({cancel}) => { if (saving) cancel(); });
  function choose(item: DegreePlan) {
    if (item.id !== selectedId) summers = false;
    selectedId = item.id;
    saveError = ''; notice = '';
    const url = new URL(window.location.href);
    if (item.id) url.searchParams.set('plan', item.id);
    else url.searchParams.delete('plan');
    replaceState(url, page.state);
  }

  function manage(next: typeof action) {
    if (!plan || saving) return;
    action = next;
    name = next === 'Rename' ? plan.name : next === 'Duplicate' ? `${plan.name.slice(0, 73)} (copy)` : '';
    saveError = '';
    manager.showModal();
  }

  async function change(patch: Partial<DegreePlan>) {
    if (plan) await persist({...plan, ...patch});
  }

  function submitPlan() {
    if (!plan || saving) return;
    if (action === 'Delete') return persist(plan, true);
    const title = name.trim();
    if (!title) return;
    if (action === 'New') return persist(emptyPlan(plan.start, title));
    if (action === 'Duplicate') return persist(copyPlan(plan, title));
    return change({name: title});
  }

  async function persist(candidate: DegreePlan, remove = false) {
    if (saving) return;
    const signal = request.signal;
    saving = true; saveError = ''; notice = '';
    try {
      if (remove) {
        await personal(`/api/degree-plans/${encodeURIComponent(candidate.id)}?revision=${candidate.revision}`, {method: 'DELETE',signal});
        if (signal.aborted) return;
        plans = plans.filter(item => item.id !== candidate.id);
        if (!plans.length) plans = [emptyPlan(candidate.start)];
        choose(plans[0]!);
      } else {
        const path = candidate.id ? '/api/degree-plan' : '/api/degree-plans';
        const next = await personal<DegreePlan>(path, {...jsonBody(candidate.id ? 'PUT' : 'POST',candidate),signal});
        if (signal.aborted) return;
        plans = candidate.id ? plans.map(item => item.id === next.id ? next : item) : [...plans.filter(item => item.id), next];
        choose(next);
      }
      dialog.close();
      manager.close();
    } catch (issue) {
      if (!signal.aborted) saveError = issue instanceof PersonalApiError ? issue.message : 'Could not save this change. Please try again.';
    } finally {
      if (!signal.aborted) saving = false;
    }
  }

  function openPicker(term: string, code = '', suggested = '') {
    destination = term; editing = code; course = ''; suggestion = suggested;
    notice = ''; saveError = ''; pickerInstance++; dialog.showModal();
  }
  function add(codes: string[]) {
    if (!plan) return;
    const courses = placeCourses(plan, history, codes, destination);
    if (courses.length === plan.courses.length) { notice = 'These courses are already in your plan or profile.'; return; }
    void change({courses});
  }
  function shift(start: number) {
    if (!plan) return;
    const next = planTerms(start);
    void change({start, courses: plan.courses.map(item => ({...item, term: next[terms.indexOf(item.term)]}))});
  }
</script>

<svelte:head><title>Four-year degree plan · CMU Courses</title></svelte:head>
<svelte:window onbeforeunload={event => { if (saving) event.preventDefault(); }} />
<main class="profile-page">
  <header class="profile-header">
    <a href="/schedules"><ArrowLeft size={15}/> Weekly schedules</a>
    <div class="line">
      <h1>Four-year degree plan</h1>
      {#if plan}<span role="status">{saving ? 'Saving...' : saveError ? 'Change failed' : plan.revision ? 'Saved' : 'Changes save automatically'}</span>{/if}
    </div>
    {#if plan}
      <div class="plan-controls">
        <label>Plan
          <select disabled={saving} value={plan.id} onchange={event => {
            const selected = plans.find(item => item.id === event.currentTarget.value);
            if (selected) choose(selected);
          }}>
            {#each plans as item (item.id)}
              <option value={item.id}>{item.name}</option>
            {/each}
          </select>
        </label>
        <button class="primary" disabled={saving} onclick={() => manage('New')}><Plus size={15}/> New plan</button>
        {#if plan.id}
          <button disabled={saving} onclick={() => manage('Duplicate')}>Duplicate</button>
          <button disabled={saving} onclick={() => manage('Rename')}>Rename</button>
          <button disabled={saving} onclick={() => manage('Delete')}>Delete</button>
        {/if}
      </div>
      <div class="metrics">
        <label>First fall
          <select disabled={saving} value={plan.start} onchange={event => {
            const select = event.currentTarget;
            const start = Number(select.value);
            select.value = String(plan?.start);
            if (!plan?.courses.length || confirm('Shift planned courses to the same semesters in the new four-year range?')) shift(start);
          }}>
            {#each Array.from({length: 13}, (_, i) => year - 8 + i).concat(plan.start).filter((value,i,list) => list.indexOf(value) === i).sort() as start}
              <option value={start}>{start}</option>
            {/each}
          </select>
        </label>
        <div><strong>{totalUnits(completed)}</strong> completed units</div>
        <div><strong>{totalUnits(entries.filter(entry => entry.status === 'taking'))}</strong> current units</div>
        <div><strong>{totalUnits(entries.filter(entry => entry.status === 'planned'))}</strong> planned units</div>
        <div class="total"><strong>{total}{plan.units ? ` / ${plan.units}` : ''}</strong> projected units
          {#if plan.units}<progress value={total} max={plan.units} aria-label="Projected degree units"></progress>{Math.max(0,plan.units-total)} remaining{/if}
        </div>
      </div>
    {/if}
  </header>
  <div class="profile-content">
    {#if $session.status === 'loading'}<p role="status">Loading...</p>
    {:else if !$loggedIn}
      <SignInNotice message="plan your degree" />
      {#if $session.status === 'unavailable'}<button onclick={refreshSession}>Retry sign-in</button>{/if}
    {:else if error}<div role="alert">{error} <button onclick={() => retry++}>Retry</button></div>
    {:else if !plan}<p role="status">Loading your courses and schedules...</p>
    {:else}
      {#if saveError}<div class="profile-message" role="alert">{saveError} <button onclick={() => retry++}>Reload plan</button></div>{/if}
      {#if catalogError}<div role="alert">Course details unavailable. <button onclick={() => catalogRetry++}>Retry</button></div>{/if}
      <div class="workspace">
        <div>
          <div class="line">
            <div class="links"><a href="/profile/completed">Courses taken</a> <a href="/profile/current">Currently taking</a> <a href="#requirements">Requirements &darr;</a></div>
            <label class="toggle"><input type="checkbox" checked={showSummer} disabled={showSummer && !summers}
              onchange={event => summers = event.currentTarget.checked} /> Summers</label>
          </div>
          {#if outside.length}<details class="prior"><summary>{outside.length} courses outside these four years · {totalUnits(outside)} units included</summary>
            {#each outside as item}<p>{item.code} · {termLabel(item.term)} · {item.status}</p>{/each}</details>{/if}
          {#if missing.length}<p class="note">Units unavailable or zero for {missing.map(entry => entry.code).join(', ')}.</p>{/if}
          {#each [0,1,2,3] as i}
            <section class="year">
              <h2>Year {i + 1} <span>{plan.start + i}&ndash;{plan.start + i + 1}</span></h2>
              <div class="semesters" class:summer={showSummer}>
                {#each terms.slice(i * 3, i * 3 + (showSummer ? 3 : 2)) as term (term)}
                  {@const rows = entries.filter(entry => entry.term === term)}
                  <article>
                    <div class="line"><h3>{termLabel(term)}</h3><span>{totalUnits(rows)} units</span></div>
                    {#each rows as row (row.code)}
                      {@const info = catalog.get(row.code)}
                      <div class="course">
                        <div>
                          <strong>{row.code}</strong> · {row.units || '?'} units
                          <p>{info?.name || 'Course details unavailable'}</p>
                          {#if row.status === 'planned'}
                            {#if info}
                              {#each warnings(info, term, entries) as issue}<small>{issue}</small>{/each}
                            {/if}
                          {:else}<small>{row.status === 'taken' ? 'Completed' : 'In progress'}</small>{/if}
                        </div>
                        {#if row.status === 'planned'}
                          <button class="edit" disabled={saving} aria-label={`Move or remove ${row.code}`} onclick={() => openPicker(term, row.code)}><ArrowRightLeft size={16}/></button>
                        {/if}
                      </div>
                    {/each}
                    <button class="add" disabled={saving} aria-label={`Add course to ${termLabel(term)}`} onclick={() => openPicker(term)}><Plus size={16}/> Add course</button>
                    {#each schedules.filter(item => shortTerm(item.term_id) === term) as schedule}
                      <a href={`/schedules?id=${encodeURIComponent(schedule.id)}`}>{schedule.name} ↗</a>
                    {/each}
                  </article>
                {/each}
              </div>
            </section>
          {/each}
          <p class="note">Course history comes from your profile. Planned courses use catalog units and past offerings. Verify future sections and prerequisites before registering.</p>
        </div>
        <aside id="requirements">
          {#key plan.id}
            <PlanRequirements {plan} {entries} busy={saving} change={change} add={code => openPicker(nextTerm, '', code)}/>
          {/key}
        </aside>
      </div>
    {/if}
  </div>
</main>

<dialog bind:this={manager} aria-labelledby="manage-title" class="profile-page" oncancel={event => { if (saving) event.preventDefault(); }}>
  {#if plan}
    <form onsubmit={event => { event.preventDefault(); void submitPlan(); }}>
      <h2 id="manage-title">{action} plan</h2>
      {#if action === 'Delete'}
        <p>Delete "{plan.name}" and its planned courses and requirements? You cannot undo this. Your profile and weekly schedules will be kept.</p>
      {:else}
        <label>Plan name<input required maxlength="80" bind:value={name} disabled={saving} placeholder="e.g. Computer Science with a minor" /></label>
        {#if action === 'Duplicate'}<p>Copy the semesters, planned courses, requirements and unit target from "{plan.name}". You can edit each plan independently.</p>
        {:else if action === 'New'}<p>Start with your completed and current courses. Choose Duplicate to keep your planned courses and requirements.</p>{/if}
      {/if}
      {#if saveError}<p role="alert">{saveError}</p>{/if}
      <div class="line">
        <button type="button" disabled={saving} onclick={() => manager.close()}>Cancel</button>
        <button class="primary" disabled={saving || (action !== 'Delete' && !name.trim())} type="submit">
          {action === 'New' ? 'Create plan' : action === 'Rename' ? 'Save name' : action + ' plan'}
        </button>
      </div>
    </form>
  {/if}
</dialog>

<dialog bind:this={dialog} aria-labelledby="edit-title" class="profile-page" oncancel={event => { if (saving) event.preventDefault(); }}>
  {#if plan}
    <div class="line">
      <h2 id="edit-title">{editing ? `Edit ${editing}` : 'Add to plan'}</h2>
      <button disabled={saving} onclick={() => dialog.close()}>Cancel</button>
    </div>
    <label>Semester<select bind:value={destination} disabled={saving}>
      {#each terms as term}<option value={term}>{termLabel(term)}</option>{/each}
    </select></label>
    {#if editing}
      <div class="line">
        <button disabled={saving} onclick={() => void change({courses: plan!.courses.filter(item => item.code !== editing)})}>Remove course</button>
        <button class="primary" disabled={saving || plan.courses.some(item => item.code === editing && item.term === destination)}
          onclick={() => void change({courses: plan!.courses.map(item => item.code === editing ? {...item, term: destination} : item)})}>Move course</button>
      </div>
    {:else}
      {#if suggestion}<button class="primary" disabled={saving} onclick={() => add([suggestion])}>Add {suggestion}</button>{/if}
      {#key pickerInstance}
        <ProfileCoursePicker term="" bind:value={course} disabled={saving} />
      {/key}
      <button class="primary" disabled={saving || !course} onclick={() => add([course])}>Add course</button>
      {#if schedules.length}
        <h3>Copy a weekly schedule</h3>
        <p>Copies new course codes into the selected semester.</p>
        {#each schedules as schedule}
          {@const codes = schedule.items.map(item => item.course_code)}
          <button disabled={saving || !codes.length} onclick={() => add(codes)}>{schedule.name} · {termLabel(schedule.term_id)} · {codes.length} courses</button>
        {/each}
      {/if}
      {#if saved.length}
        <h3>Saved courses</h3>
        {#each saved as item}
          <button disabled={saving || entries.some(entry => entry.code === item.code)} onclick={() => add([item.code])}>+ {item.code} · {item.name}</button>
        {/each}
      {/if}
    {/if}
    {#if notice || saveError}<p role="alert">{saveError || notice}</p>{/if}
  {/if}
</dialog>

<style>
  .profile-header, .profile-content { padding: 22px clamp(16px, 4vw, 64px); }
  .line, .metrics, .links, a, .add, .toggle { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
  .line { justify-content: space-between; }
  .profile-header > a { margin-bottom: 10px; }
  a, .add { color: var(--color-brand); font-size: 14px; gap: 6px; }
  a:hover { text-decoration: underline; }
  .plan-controls { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-top: 16px; }
  .plan-controls label { flex-direction: row; align-items: center; gap: 10px; min-width: 0; max-width: 100%; }
  .plan-controls select { width: min(300px, 64vw); }
  .plan-controls .primary { display: flex; align-items: center; gap: 5px; color: var(--color-bg-primary); background: var(--color-brand); }
  form { display: grid; gap: 16px; overflow-wrap: anywhere; }
  .metrics { gap: 16px 36px; margin-top: 18px; font-size: 14px; }
  .metrics label, .toggle { flex-direction: row; }
  .metrics strong { font-size: 20px; font-weight: 500; }
  .total { color: var(--color-brand); }
  progress { display: block; width: 100%; height: 6px; margin: 6px 0; accent-color: var(--color-brand); }
  .workspace { display: grid; grid-template-columns: minmax(0,1fr) minmax(300px, 28%); gap: 28px; align-items: start; }
  .links { gap: 16px; }
  .year { margin: 20px 0; }
  .year h2 { margin-bottom: 10px; }
  .line span, h2 span, .note, dialog p, .prior { font-size: 13px; color: var(--color-fg-gray); }
  h2 span { margin-left: 6px; font-weight: 400; }
  .semesters { display: grid; grid-template-columns: repeat(2, minmax(0,1fr)); gap: 12px; }
  .summer { grid-template-columns: repeat(3, minmax(0,1fr)); }
  article, aside { padding: 16px; border: 1px solid var(--color-border); border-radius: 10px; background: var(--color-bg-primary); min-width: 0; }
  article { display: flex; flex-direction: column; gap: 10px; overflow-wrap: anywhere; }
  aside { padding: 20px; }
  h3, strong { font-weight: 600; font-size: 14px; }
  .course { display: flex; justify-content: space-between; gap: 6px; align-items: start; padding: 10px 0 0; border-top: 1px solid var(--color-border); font-size: 13px; }
  .course p { margin-top: 2px; }
  small { display: block; margin-top: 4px; font-size: 12px; color: var(--color-fg-gray); }
  .profile-page .edit { display: grid; place-items: center; padding: 6px; min-width: 34px; border: 0; }
  .profile-page .add { border: 1px dashed var(--color-border-strong); justify-content: center; border-radius: 6px; margin-top: auto; }
  .prior { margin-top: 12px; }
  summary { cursor: pointer; }
  dialog { position: fixed; margin: auto; padding: 24px; width: min(460px, 94vw); max-height: 88dvh; overflow: auto; background: var(--color-bg-primary); border-radius: 12px; }
  dialog::backdrop { background: #10182066; }
  dialog > :is(label, h3, button, p, .line), dialog :global(.course-picker) { margin-top: 14px; }
  dialog > button { width: 100%; }
  dialog .primary { color: var(--color-bg-primary); background: var(--color-brand); }
  dialog :global(.course-results) { position: static; }
  @media(max-width: 1100px) { .workspace { grid-template-columns: minmax(0, 1fr); } }
  @media(max-width: 700px) { .semesters { grid-template-columns: minmax(0,1fr); } .metrics { gap: 12px 18px; } }
</style>
