<script lang="ts">
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import type { Course, Grade, HyperplanningGrades } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { formatRelative } from '#lib/utils/format.js';
	import {
		currentSchoolYearGrades,
		gradeTone,
		latestHyperplanning,
		latestMoodle,
		type LatestGradeItem
	} from '#lib/utils/grades.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { LATEST_GRADES_COUNT, latestGrades } from '#lib/utils/today.js';

	/**
	 * Dernières notes de l'accueil : celles d'Hyperplanning dès qu'un relevé contient des notes,
	 * sinon (Hyperplanning non renseigné, jamais lu ou sans note) celles de Moodle de l'année
	 * scolaire en cours (les cours servent à dater les notes sans date).
	 *
	 * Comme la carte « Dernières notes » de la maquette du site : matière à gauche, note à droite,
	 * fine barre au dégradé du logo en bas.
	 */
	interface Props {
		grades: Resource<Grade[]>;
		courses: Resource<Course[]>;
		/** Notes Hyperplanning connues (`null` tant qu'elles ne sont pas chargées). */
		hyperplanning: HyperplanningGrades | null;
		now: Date;
		class?: ClassValue;
	}

	let { grades, courses, hyperplanning, now, class: className }: Props = $props();

	const hpReport = $derived(
		hyperplanning && hyperplanning.status !== 'notConfigured' ? hyperplanning.report : null
	);
	const fromHyperplanning = $derived(hpReport !== null && hpReport.grades.length > 0);
	const latest = $derived<LatestGradeItem[]>(
		hpReport && fromHyperplanning
			? latestHyperplanning(hpReport, LATEST_GRADES_COUNT)
			: latestMoodle(
					latestGrades(
						currentSchoolYearGrades(grades.data ?? [], courses.data ?? [], now).grades
					)
				)
	);
	const gradesHref = $derived(
		fromHyperplanning ? resolve('/grades') : `${resolve('/grades')}?vue=moodle`
	);

	const rowClass =
		'flex items-center gap-3 rounded-control px-2 py-2 transition-colors hover:bg-surface-hover';

	/** Pastille de note (pilule) : mêmes couleurs que les badges du kit, en plus grand. */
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
				<div class="flex-1 space-y-1.5">
					<Skeleton class="h-3.5 w-3/4" />
					<Skeleton class="h-3 w-1/2" />
				</div>
				<Skeleton class="h-7 w-16 rounded-pill" />
			</div>
		{/each}
	</div>
{/snippet}

{#snippet list(items: LatestGradeItem[])}
	<ul class="-mx-2 space-y-1">
		{#each items as grade (grade.id)}
			<li>
				<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- gradesHref vient de resolve() -->
				<a href={gradesHref} class={rowClass}>
					<span class="min-w-0 flex-1">
						<span class="block truncate text-[15px] font-medium">{grade.title}</span>
						<span class="block truncate text-[13px] text-muted">
							{grade.subject}{grade.date
								? ` · ${formatRelative(grade.date, now)}`
								: ''}
						</span>
					</span>
					<span
						class={[
							'inline-flex h-7 min-w-14 shrink-0 items-center justify-center rounded-pill px-3 text-sm font-semibold whitespace-nowrap tabular-nums ring-1 ring-inset',
							chipTones[gradeTone(grade.on20)]
						]}
					>
						{grade.value}
					</span>
				</a>
			</li>
		{/each}
	</ul>
{/snippet}

<Card title="Dernières notes" icon={GraduationCap} iconColor="rose" class={className}>
	{#snippet actions()}
		<!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- gradesHref vient de resolve() -->
		<a href={gradesHref} class="text-[13px] font-medium text-primary hover:underline">
			Toutes les notes
		</a>
	{/snippet}
	{#if fromHyperplanning}
		{@render list(latest)}
	{:else}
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
						title="Pas encore de note cette année"
						description="Tes prochaines notes s'afficheront ici dès leur publication."
						class="py-6"
					/>
				{:else}
					{@render list(latest)}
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
	{/if}
	<div class="mt-4 h-1.5 rounded-pill bg-gradient-brand" aria-hidden="true"></div>
</Card>
