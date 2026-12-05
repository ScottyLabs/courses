<script lang="ts">
  import DesignIcon from './DesignIcon.svelte';
  import FilterRange from './FilterRange.svelte';
  import { Star } from '@lucide/svelte';
  import { canAccessMemberData } from '$lib/session';
  import SignInNotice from './SignInNotice.svelte';
  import type { SearchFilters, FilterChoices } from '$lib/search';
  import { termLabel } from '$lib/course-offerings';
  import { collegeLabel, curriculumLabel, categoryLabel, compareCurricula } from '$lib/gened-labels';
  let { filters, choices, onfilter, onreset, onhide }: {
    filters: SearchFilters; choices: FilterChoices;
    onfilter: (key: string, value: string) => void; onreset: () => void;
    onhide: () => void;
  } = $props();
  let college = $state('');
  let curriculum = $state('');
  const colleges = $derived([...new Set(choices.geneds.map(({ college }) => college))].toSorted((first, second) => collegeLabel(first).localeCompare(collegeLabel(second))));
  const selectedGened = $derived(choices.geneds.find(({ id }) => id === filters.gened));
  const selectedCollege = $derived(selectedGened?.college || college);
  const curricula = $derived([...new Set(choices.geneds.filter(gened => gened.college === selectedCollege).map(({ curriculum }) => curriculum))].toSorted(compareCurricula));
  const selectedCurriculum = $derived(selectedGened?.curriculum || curriculum || (curricula.length === 1 ? curricula[0] : ''));
  const eligibilityTerm = $derived(choices.geneds.find(gened => gened.college === selectedCollege && gened.curriculum === selectedCurriculum)?.eligibilityTerm);
</script>

<aside aria-label="Course filters">
  <div class="filter-heading"><h1>Filter by</h1><button onclick={onhide}>Hide <DesignIcon name="chevron-left" /></button></div>
  <div class="filter-scroll">
  <div class="filters">
    <details open>
      <summary><DesignIcon name="department" />Department<DesignIcon name="chevron-down" /></summary>
      <select aria-label="Department" value={filters.department} onchange={(e) => onfilter('department', e.currentTarget.value)}>
        <option value="">All departments</option>
        {#each choices.departments as department}<option value={department.id}>{department.name}</option>{/each}
      </select>
    </details>
    <details open>
      <summary><DesignIcon name="units" />Units<DesignIcon name="chevron-down" /></summary>
      <FilterRange label="units" min={0} max={24} step={0.5} lower={Number(filters.minUnits || 0)} upper={Number(filters.maxUnits || 24)}
        onlower={value => onfilter('minUnits', value)} onupper={value => onfilter('maxUnits', value)} />
      <div class="unit-presets">
        {#each [6, 9, 12, 15] as units}
          <button class:chosen={filters.minUnits === String(units) && filters.maxUnits === String(units)}
            aria-pressed={filters.minUnits === String(units) && filters.maxUnits === String(units)}
            onclick={() => onfilter('units', filters.minUnits === String(units) && filters.maxUnits === String(units) ? '' : String(units))}>{units} Units</button>
        {/each}
      </div>
    </details>
    <details open>
      <summary><Star size={20} strokeWidth={1.5} />FCE rating<DesignIcon name="chevron-down" /></summary>
      <p class="filter-hint">Overall course rating · out of 5</p>
      {#if !$canAccessMemberData}<SignInNotice message="use FCE rating filters" />{/if}
      <fieldset disabled={!$canAccessMemberData} aria-label="FCE rating filter" class="private-controls">
      <FilterRange label="FCE rating" min={0} max={5} step={0.1} lower={Number(filters.minFce || 0)} upper={Number(filters.maxFce || 5)}
        onlower={value => onfilter('minFce', value)} onupper={value => onfilter('maxFce', value)} />
      <div class="unit-presets" aria-label="FCE rating presets">
        {#each [3, 3.5, 4, 4.5] as rating}
          {@const selected = filters.minFce === String(rating) && !filters.maxFce}
          <button class:chosen={selected} aria-pressed={selected} aria-label={`FCE rating ${rating} and above`}
            onclick={() => onfilter('fce', selected ? '' : String(rating))}>{rating}+</button>
        {/each}
      </div>
      </fieldset>
    </details>
    <details open>
      <summary><DesignIcon name="offered" />Offered in<DesignIcon name="chevron-down" /></summary>
      <select aria-label="Offered in" value={filters.offeredIn} onchange={(e) => onfilter('offeredIn', e.currentTarget.value)}>
        <option value="">Any semester</option><option value="fall">Fall</option><option value="spring">Spring</option><option value="summer">Summer</option>
      </select>
    </details>
    <details open>
      <summary><DesignIcon name="level" />Course Level<DesignIcon name="chevron-down" /></summary>
      <select aria-label="Course level" value={filters.level} onchange={(e) => onfilter('level', e.currentTarget.value)}>
        <option value="">None</option>{#each [0,100,200,300,400,500,600,700,800,900] as level}<option value={level}>{level} level</option>{/each}
      </select>
    </details>
    <details open>
      <summary><DesignIcon name="gened" />GenEd<DesignIcon name="chevron-down" /></summary>
      <select aria-label="GenEd college" disabled={choices.geneds.length === 0} value={selectedCollege} onchange={(e) => { college = e.currentTarget.value; curriculum = ''; onfilter('gened', ''); }}>
        <option value="">Select College</option>{#each colleges as value}<option value={value}>{collegeLabel(value)}</option>{/each}
      </select>
      {#if choices.geneds.length === 0}<p class="filter-hint">GenEd categories are currently unavailable.</p>{/if}
      {#if curricula.length > 1}
      <select aria-label="GenEd degree and catalog" title={selectedCurriculum ? curriculumLabel(selectedCurriculum) : 'Select degree and entry year'} value={selectedCurriculum} onchange={(e) => { curriculum = e.currentTarget.value; onfilter('gened', ''); }}>
        <option value="">Select Degree / Entry Year</option>{#each curricula as value}<option value={value}>{curriculumLabel(value)}</option>{/each}
      </select>
      {/if}
      <select aria-label="GenEd category" title={selectedGened ? categoryLabel(selectedGened.category) : 'Select GenEd category'} disabled={!selectedCollege || !selectedCurriculum} value={filters.gened} onchange={(e) => onfilter('gened', e.currentTarget.value)}>
        <option value="">Select GenEd Category</option>
        {#each choices.geneds.filter(gened => gened.college === selectedCollege && gened.curriculum === selectedCurriculum) as gened}<option value={gened.id}>{categoryLabel(gened.category)}</option>{/each}
      </select>
      {#if eligibilityTerm}<p class="filter-hint">Approved-course lists for {termLabel(eligibilityTerm)}.</p>{/if}
      {#if selectedCollege}<p class="filter-hint">Approval can depend on your major, section, and term. Check your degree requirements in Stellic.</p>{/if}
    </details>
    <button class="reset" onclick={() => { college = ''; curriculum = ''; onreset(); }}>Reset</button>
  </div>
  <section class="fce"><h2>Aggregate FCEs</h2>
    {#if !$canAccessMemberData}<SignInNotice message="view and aggregate FCE ratings and workload" />{/if}
    <fieldset disabled={!$canAccessMemberData} aria-label="FCE aggregation" class="private-controls">
    <label class="semester-count">Semesters to show
      <select aria-label="Semesters to show" value={filters.fceSemesters} onchange={event => onfilter('fceSemesters', event.currentTarget.value)}><option value="2">2</option><option value="4">4</option><option value="6">6</option><option value="all">All</option></select>
    </label>
    <div class="seasons">{#each [{id: 'S', name: 'Spring'}, {id: 'M', name: 'Summer'}, {id: 'F', name: 'Fall'}] as season}<label><input type="checkbox" checked={filters.fceSeasons.includes(season.id)} onchange={event => onfilter('fceSeasons', event.currentTarget.checked ? [...filters.fceSeasons, season.id].sort().join('') : filters.fceSeasons.replace(season.id, ''))} /><span>{season.name}</span></label>{/each}</div>
    <p class="filter-hint">Most recent matching semesters per course, weighted by survey responses.</p>
    </fieldset>
  </section>
  </div>
</aside>

<style>
  aside { display: flex; flex-direction: column; width: 340px; flex-shrink: 0; min-height: 0; background: var(--color-bg-primary); border-right: 1px solid var(--color-border); color: var(--color-fg-black); }
  .filter-heading { flex-shrink: 0; }
  .filter-scroll { flex: 1; min-height: 0; overflow-y: auto; overflow-x: hidden; }
  .filter-scroll::-webkit-scrollbar { width: 4px; }
  .filter-scroll::-webkit-scrollbar-track { background: #bababa; border-radius: 32px; }
  .filter-scroll::-webkit-scrollbar-thumb { background: #808080; border-radius: 32px; }
  .filter-heading { display: flex; align-items: center; justify-content: space-between; height: 72px; padding: 20px 24px; }
  h1, h2 { font-size: 16px; font-weight: 500; }
  button { cursor: pointer; }
  .filter-heading button { display: flex; align-items: center; gap: 8px; font-size: 14px; font-weight: 600; }
  .filters { min-width: 0; margin-inline: 24px; padding-bottom: 24px; display: flex; flex-direction: column; gap: 18px; }
  summary { display: flex; align-items: center; gap: 4px; font-size: 14px; font-weight: 600; cursor: pointer; list-style: none; }
  summary::-webkit-details-marker { display: none; }
  summary :global(.design-icon:last-child) { margin-left: auto; }
  details:not([open]) summary :global(.design-icon:last-child) { transform: rotate(180deg); }
  details:not([open]) { padding-bottom: 8px; border-bottom: 1px solid var(--color-border); }
  select { margin-top: 8px; height: 36px; width: 100%; border: 1px solid var(--color-fg-light-gray); border-radius: 8px; padding: 6px 30px 6px 12px; font-size: 13px; color: var(--color-fg-gray); background: var(--color-bg-primary) url('/design/search/selector.svg') no-repeat right 14px center; background-size: 20px; }
  select:disabled { opacity: .55; }
  select:disabled { background-image: url('/design/search/selector-disabled.svg'); }
  .filter-hint { margin-top: 6px; color: var(--color-fg-gray); font-size: 12px; line-height: 16px; }
  .private-controls { min-width: 0; border: 0; margin: 0; padding: 0; }
  .private-controls:disabled { opacity: .45; }
  .private-controls:disabled button { cursor: not-allowed; }
  .unit-presets { display: flex; gap: 8px; margin-top: 8px; }
  .unit-presets button { flex: 1; padding: 8px 4px; border: 1px solid var(--color-fg-light-gray); border-radius: 100px; font-size: 12px; }
  .chosen { background: var(--color-border); }
  .reset { background: var(--color-bg-secondary); border-radius: 100px; padding: 9px 16px; font-size: 14px; font-weight: 600; }
  .fce { border-top: 1px solid var(--color-border); padding: 24px; }
  .semester-count { display: flex; align-items: center; gap: 16px; margin-top: 12px; font-size: 14px; font-weight: 600; white-space: nowrap; }
  .semester-count select { height: 28px; min-width: 0; flex: 1; margin: 0; border-radius: 8px; font-size: 12px; font-weight: 400; padding-block: 3px; background-image: none; }
  .seasons { display: flex; justify-content: space-between; gap: 10px; margin-top: 12px; }
  .seasons label { display: flex; align-items: center; gap: 6px; font-size: 12px; font-weight: 600; padding: 6px 0; }
  .seasons input { width: 16px; height: 16px; padding: 0; border: 1px solid var(--color-fg-light-gray); border-radius: 4px; color: var(--color-fg-black); }
  .seasons input:checked { background: transparent url('/design/search/checked.svg') center / 16px no-repeat; border-color: transparent; }
  @media (min-width: 761px) and (max-width: 1100px) { aside { width: 320px; } .filters { width: auto; margin-inline: 24px; } .seasons label { gap: 6px; padding: 4px 0; } }
  @media (min-width: 761px) { aside { position: sticky; top: 0; height: 100dvh; } }
  @media (max-width: 760px) { aside { width: 100%; border-right: 0; border-bottom: 1px solid var(--color-border); } .filters { width: auto; margin-inline: 24px; } .filter-scroll { overflow: visible; } }
</style>
