<script lang="ts">
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import type { Grade } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { formatRelative, parseDate } from '#lib/utils/format.js';
	import { displayGrade, gradeOn20, gradeTone } from '#lib/utils/grades.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { latestGrades } from '#lib/utils/today.js';

	interface Props {
		grades: Resource<Grade[]>;
		now: Date;
		class?: ClassValue;
	}

	let { grades, now, class: className }: Props = $props();

	const latest = $derived(latestGrades(grades.data ?? []));
	// Les notes Moodle se consultent dans le second onglet de la page Notes.
	const gradesHref = `${resolve('/grades')}?vue=moodle`;

	/** Pastille de note : mêmes couleurs que les badges du kit, en plus grand. */
	const chipTones: Record<ReturnType<typeof gradeTone>, string> = {
		success: 'bg-success-soft text-success-soft-foreground ring-success/20',
		warning: 'bg-warning-soft text-warning-soft-foreground ring-warning/25',
		danger: 'bg-danger-soft text-danger-soft-foreground ring-danger/15',
		neutral: 'bg-surface-muted text-foreground ring-border'
	};
</script>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<div class="flex items-center gap-3 px-2">
				<Skeleton class="h-8 w-24 rounded-lg" />
				<div class="flex-1 space-y-1.5">
					<Skeleton class="h-3.5 w-3/4" />
					<Skeleton class="h-3 w-1/2" />
				</div>
			</div>
		{/each}
	</div>
{/snippet}

<!-- eslint-disable svelte/no-navigation-without-resolve -- gradesHref vient de resolve() -->
<Card title="Dernières notes" class={className}>
	{#snippet actions()}
		<a href={gradesHref} class="text-[13px] font-medium text-primary hover:underline">
			Toutes les notes
		</a>
	{/snippet}
	<ConnectGate
		service="moodle"
		compact
		description="Vos dernières notes Moodle apparaîtront ici."
		loading={skeleton}
	>
		{#if grades.data}
			{#if latest.length === 0}
				<EmptyState
					icon={GraduationCap}
					title="Pas encore de note"
					description="Tes prochaines notes Moodle s'afficheront ici dès leur publication."
					class="py-6"
				/>
			{:else}
				<ul class="-mx-2 space-y-1">
					{#each latest as grade (grade.id)}
						{@const gradedAt = parseDate(grade.gradedAt)}
						<li>
							<a
								href={gradesHref}
								class="flex items-center gap-3.5 rounded-control px-2 py-2 transition-colors hover:bg-surface-hover"
							>
								<span
									class={[
										'inline-flex h-8 min-w-24 shrink-0 items-center justify-center rounded-lg px-2.5 text-sm font-semibold whitespace-nowrap tabular-nums ring-1 ring-inset',
										chipTones[gradeTone(gradeOn20(grade))]
									]}
								>
									{displayGrade(grade)}
								</span>
								<span class="min-w-0 flex-1">
									<span class="block truncate text-sm font-medium">
										{grade.itemName}
									</span>
									<span class="block truncate text-[13px] text-muted">
										{grade.courseName}{gradedAt
											? ` · ${formatRelative(gradedAt, now)}`
											: ''}
									</span>
								</span>
							</a>
						</li>
					{/each}
				</ul>
			{/if}
		{:else if grades.error}
			<ErrorState
				error={grades.error}
				service="moodle"
				compact
				retrying={grades.loading}
				onretry={() => void grades.load()}
			/>
		{:else}
			{@render skeleton()}
		{/if}
	</ConnectGate>
</Card>
