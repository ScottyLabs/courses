<script lang="ts">
	import DesignIcon from './DesignIcon.svelte';
	import { canAccessMemberData } from '$lib/session';

	let { code, name, department, units, hoursPerWeek, embedded = false }: {
		code: string;
		name: string;
		department: string;
		units?: number;
        embedded?: boolean;
		hoursPerWeek?: number;
	} = $props();
</script>

<a style:border-width={embedded ? "0" : undefined} href={`/courses/${encodeURIComponent(code)}`} class="block min-w-0 cursor-pointer rounded-[10px] border border-border bg-bg-primary text-left md:rounded-md">
	<div class="flex flex-col justify-between gap-2 p-5">
		<div class="grid grid-cols-[max-content_1fr] items-center gap-x-2 gap-y-1 md:grid-cols-[max-content_minmax(0,1fr)_auto] md:items-start">
			<span class="font-bold text-fg-black">{code}</span>
			<span class="text-fg-black md:col-start-3 md:row-start-1"><DesignIcon name="external" size={18} /></span>
			<span class="col-span-2 min-w-0 font-medium wrap-break-word text-fg-black md:col-span-1 md:col-start-2 md:row-start-1">
				{name}
			</span>
		</div>
		<span class="text-sm font-semibold text-fg-gray">{department}</span>
		<div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-sm">
			<div class="flex items-center gap-1 whitespace-nowrap">
				<DesignIcon name="units" size={18} />
				<span class="font-medium text-fg-black">{units === undefined ? 'Units unavailable' : `${units} units`}</span>
			</div>
			{#if hoursPerWeek !== undefined && $canAccessMemberData}
				<div class="h-5 border-l border-border"></div>
				<div class="flex items-center gap-1 whitespace-nowrap">
					<DesignIcon name="clock" size={18} />
					<span class="font-medium text-fg-black">{hoursPerWeek.toFixed(1)} hrs/week</span>
				</div>
			{:else if hoursPerWeek !== undefined}
				<span class="text-xs text-fg-gray">Sign in with CMU to view FCE workload.</span>
			{/if}
		</div>
	</div>
</a>
