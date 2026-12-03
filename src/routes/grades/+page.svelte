<script lang="ts">
	import CalendarCheck from '@lucide/svelte/icons/calendar-check';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import { page } from '$app/state';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import GradeTable from '#lib/components/grades/GradeTable.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import {
		Badge,
		Button,
		Card,
		EmptyState,
		ErrorState,
		Segmented,
		Skeleton
	} from '#lib/components/ui/index.js';
	import { absences, extranetGradeList, moodleGrades } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import {
		formatDay,
		formatDuration,
		formatNumber,
		formatTimeRange,
		parseDate,
		plural
	} from '#lib/utils/format.js';
	import { gradeTone, groupGrades, meanOf } from '#lib/utils/grades.js';

	type Tab = 'extranet' | 'moodle' | 'absences';

	const tab = $derived.by<Tab>(() => {
		const value = page.url.searchParams.get('onglet');
		return value === 'moodle' || value === 'absences' ? value : 'extranet';
	});

	function setTab(value: Tab) {
		// Même page : seul le paramètre « onglet » change.
		const href = resolve('/grades');
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- href vient de resolve()
		void goto(value === 'extranet' ? href : `${href}?onglet=${value}`, {
			replace: true,
			reset: false
		});
	}

	$effect(() => {
		const current = tab;
		const extranet = session.extranetConnected;
		const moodle = session.moodleConnected;
		untrack(() => {
			if (current === 'extranet' && extranet) void extranetGradeList.ensure();
			if (current === 'absences' && extranet) void absences.ensure();
			if (current === 'moodle' && moodle) void moodleGrades.ensure();
		});
	});

	const active = $derived(
		tab === 'extranet' ? extranetGradeList : tab === 'moodle' ? moodleGrades : absences
	);
	const activeConnected = $derived(
		tab === 'moodle' ? session.moodleConnected : session.extranetConnected
	);

	// --- Notes de l'extranet : semestre → module ---------------------------------

	const semesters = $derived(
		groupGrades(extranetGradeList.data ?? [], (grade) => grade.period ?? 'Sans période').map(
			(semester) => {
				const modules = groupGrades(semester.grades, (grade) => grade.courseName);
				return {
					name: semester.name,
					modules,
					average: meanOf(modules.map((module) => module.average))
				};
			}
		)
	);

	// --- Notes Moodle : par cours ------------------------------------------------

	const moodleCourses = $derived(
		groupGrades(moodleGrades.data ?? [], (grade) => grade.courseName).sort((a, b) =>
			a.name.localeCompare(b.name, 'fr')
		)
	);

	// --- Absences ------------------------------------------------------------------

	const absenceList = $derived(
		[...(absences.data ?? [])].sort((a, b) => b.startsAt.localeCompare(a.startsAt))
	);
	const absenceStats = $derived.by(() => {
		let absent = 0;
		let late = 0;
		let unjustified = 0;
		let minutes = 0;
		for (const absence of absenceList) {
			if (absence.kind === 'late') late += 1;
			else absent += 1;
			if (!absence.justified) unjustified += 1;
			minutes += absence.durationMinutes ?? 0;
		}
		return { absent, late, unjustified, minutes };
	});

	const statTiles = $derived([
		{ label: 'Absences', value: String(absenceStats.absent) },
		{ label: 'Retards', value: String(absenceStats.late) },
		{ label: 'Non justifiés', value: String(absenceStats.unjustified) },
		{
			label: 'Durée totale',
			value: absenceStats.minutes > 0 ? formatDuration(absenceStats.minutes) : '—'
		}
	]);

	const tabs = [
		{ value: 'extranet' as const, label: 'Notes extranet' },
		{ value: 'moodle' as const, label: 'Notes Moodle' },
		{ value: 'absences' as const, label: 'Absences' }
	];
</script>

<PageHeader title="Notes & absences" description="Vos résultats et votre assiduité.">
	{#snippet actions()}
		{#if activeConnected}
			<Button
				variant="secondary"
				size="sm"
				loading={active.loading}
				onclick={() => void active.load()}
			>
				{#if !active.loading}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
		{/if}
	{/snippet}
</PageHeader>

<Segmented
	mode="tabs"
	label="Rubriques"
	panelId="grades-panel"
	options={tabs}
	value={tab}
	onchange={setTab}
	class="mb-5"
/>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<Card>
				<Skeleton class="mb-4 h-5 w-1/3" />
				<Skeleton lines={3} />
			</Card>
		{/each}
	</div>
{/snippet}

{#snippet failure()}
	<Card>
		<ErrorState
			error={active.error}
			service={tab === 'moodle' ? 'moodle' : 'extranet'}
			retrying={active.loading}
			onretry={() => void active.load()}
		/>
	</Card>
{/snippet}

<div
	id="grades-panel"
	role="tabpanel"
	aria-label={tabs.find((entry) => entry.value === tab)?.label}
>
	{#if tab === 'extranet'}
		<ConnectGate
			service="extranet"
			description="Vos notes par semestre et par module, avec vos moyennes, apparaîtront ici."
			loading={skeleton}
		>
			{#if extranetGradeList.data}
				{#if semesters.length === 0}
					<Card>
						<EmptyState
							icon={GraduationCap}
							title="Aucune note pour le moment"
							description="Vos notes apparaîtront ici dès leur publication sur l'extranet."
						/>
					</Card>
				{:else}
					<div class="space-y-8">
						{#each semesters as semester, index (semester.name)}
							{@const tone = gradeTone(semester.average)}
							<section aria-labelledby="semester-{index}">
								<div class="mb-3 flex items-baseline justify-between gap-4">
									<h2 id="semester-{index}" class="text-base font-semibold">
										{semester.name}
									</h2>
									{#if semester.average !== null}
										<p class="text-sm text-muted">
											Moyenne indicative :
											<span
												class={[
													'text-base font-semibold tabular-nums',
													tone === 'danger'
														? 'text-danger'
														: 'text-foreground'
												]}
											>
												{formatNumber(semester.average)} / 20
											</span>
										</p>
									{/if}
								</div>
								<div class="space-y-3">
									{#each semester.modules as module (module.name)}
										<GradeTable group={module} showCoefficient />
									{/each}
								</div>
							</section>
						{/each}
						<p class="text-[12px] text-muted">
							Les moyennes sont calculées par Ynov Desk à partir des notes et
							coefficients publiés ; seules les moyennes officielles de l'extranet
							font foi.
						</p>
					</div>
				{/if}
			{:else if extranetGradeList.error}
				{@render failure()}
			{:else}
				{@render skeleton()}
			{/if}
		</ConnectGate>
	{:else if tab === 'moodle'}
		<ConnectGate
			service="moodle"
			description="Les notes de vos cours Moodle apparaîtront ici."
			loading={skeleton}
		>
			{#if moodleGrades.data}
				{#if moodleCourses.length === 0}
					<Card>
						<EmptyState
							icon={GraduationCap}
							title="Aucune note Moodle"
							description="Aucune activité notée dans vos cours pour le moment."
						/>
					</Card>
				{:else}
					<div class="space-y-3">
						{#each moodleCourses as course (course.name)}
							<GradeTable group={course} />
						{/each}
					</div>
				{/if}
			{:else if moodleGrades.error}
				{@render failure()}
			{:else}
				{@render skeleton()}
			{/if}
		</ConnectGate>
	{:else}
		<ConnectGate
			service="extranet"
			description="Vos absences et retards enregistrés sur l'extranet apparaîtront ici."
			loading={skeleton}
		>
			{#if absences.data}
				{#if absenceList.length === 0}
					<Card>
						<EmptyState
							icon={CalendarCheck}
							title="Aucune absence"
							description="Aucune absence ni aucun retard enregistré. Bravo !"
						/>
					</Card>
				{:else}
					<div class="mb-5 grid gap-4 sm:grid-cols-4">
						{#each statTiles as stat (stat.label)}
							<div
								class="rounded-card border border-border bg-surface px-4 py-3 shadow-card"
							>
								<p class="text-[12px] text-muted">{stat.label}</p>
								<p class="mt-0.5 font-display text-xl font-semibold tabular-nums">
									{stat.value}
								</p>
							</div>
						{/each}
					</div>
					<Card padded={false}>
						<ul class="divide-y divide-border">
							{#each absenceList as absence, index (`${absence.id}:${index}`)}
								{@const start = parseDate(absence.startsAt)}
								{@const end = parseDate(absence.endsAt)}
								<li class="flex items-center gap-4 px-5 py-3">
									<div class="min-w-0 flex-1">
										<p class="text-sm font-medium">
											{absence.courseName ??
												(absence.kind === 'late' ? 'Retard' : 'Absence')}
										</p>
										<p class="text-[13px] text-muted">
											{#if start}
												{formatDay(start)} · {formatTimeRange(start, end)}
											{/if}
											{#if absence.durationMinutes}
												· {formatDuration(absence.durationMinutes)}
											{/if}
										</p>
										{#if absence.reason}
											<p class="mt-0.5 text-[13px] text-muted">
												Motif : {absence.reason}
											</p>
										{/if}
									</div>
									<Badge variant={absence.kind === 'late' ? 'warning' : 'info'}>
										{absence.kind === 'late' ? 'Retard' : 'Absence'}
									</Badge>
									<Badge variant={absence.justified ? 'success' : 'danger'} dot>
										{absence.kind === 'late'
											? absence.justified
												? 'Justifié'
												: 'Non justifié'
											: absence.justified
												? 'Justifiée'
												: 'Non justifiée'}
									</Badge>
								</li>
							{/each}
						</ul>
					</Card>
					<p class="mt-3 text-[12px] text-muted">
						{plural(absenceList.length, 'enregistrement')} sur l'extranet.
					</p>
				{/if}
			{:else if absences.error}
				{@render failure()}
			{:else}
				{@render skeleton()}
			{/if}
		</ConnectGate>
	{/if}
</div>
