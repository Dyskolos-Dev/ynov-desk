<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CircleCheckBig from '@lucide/svelte/icons/circle-check-big';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import MapPin from '@lucide/svelte/icons/map-pin';
	import { untrack } from 'svelte';

	import { resolve } from '$app/paths';
	import { listEvents, listIcalSubscriptions } from '#lib/api/index.js';
	import type { Grade } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import ServiceConnect from '#lib/components/auth/ServiceConnect.svelte';
	import Welcome from '#lib/components/auth/Welcome.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import {
		assignments,
		extranetGradeList,
		moodleGrades,
		notifications,
		profile
	} from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { upcomingAssignments } from '#lib/utils/assignments.js';
	import { toDisplayEvents } from '#lib/utils/calendar.js';
	import {
		dayRange,
		formatDay,
		formatDue,
		formatRelative,
		formatShortDate,
		formatTime,
		parseDate
	} from '#lib/utils/format.js';
	import { displayGrade, gradeOn20, gradeTone } from '#lib/utils/grades.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal } from '#lib/utils/open.js';
	import { Resource } from '#lib/utils/resource.svelte.js';

	const today = new Date();

	// L'emploi du temps du jour (toutes sources, y compris les abonnements iCal).
	const todayEvents = new Resource('list_events', async () => {
		const { from, to } = dayRange(new Date());
		const [events, subscriptions] = await Promise.all([
			listEvents(from, to),
			listIcalSubscriptions().catch(() => [])
		]);
		return toDisplayEvents(events, subscriptions);
	});

	$effect(() => {
		const ready = session.ready;
		const moodle = session.moodleConnected;
		const extranet = session.extranetConnected;
		untrack(() => {
			// Les sources du calendrier dépendent des connexions : rechargement à chaque changement.
			if (ready) void todayEvents.load();
			if (moodle) {
				void assignments.ensure(60_000);
				void notifications.ensure(60_000);
				void moodleGrades.ensure();
			}
			if (extranet) {
				void extranetGradeList.ensure();
				void profile.ensure();
			}
		});
	});

	const firstName = $derived(
		profile.data?.firstName ??
			session.auth.moodle?.fullName?.split(' ')[0] ??
			session.auth.extranet?.fullName?.split(' ')[0] ??
			null
	);

	const upcoming = $derived(upcomingAssignments(assignments.data ?? []).slice(0, 5));
	const unread = $derived((notifications.data ?? []).filter((item) => !item.read));

	/** Dernières notes des deux plateformes, les plus récentes d'abord. */
	const recentGrades = $derived.by(() => {
		const all: Grade[] = [
			...(session.moodleConnected ? (moodleGrades.data ?? []) : []),
			...(session.extranetConnected ? (extranetGradeList.data ?? []) : [])
		];
		return all
			.filter((grade) => grade.gradedAt !== null && displayGrade(grade) !== '—')
			.sort((a, b) => (b.gradedAt ?? '').localeCompare(a.gradedAt ?? ''))
			.slice(0, 6);
	});
	const gradeSources = $derived(
		[
			session.moodleConnected ? moodleGrades : null,
			session.extranetConnected ? extranetGradeList : null
		].filter((source) => source !== null)
	);
	const gradesLoading = $derived(gradeSources.some((source) => source.initialLoading));
	const gradesError = $derived(
		gradeSources.length > 0 && gradeSources.every((source) => source.error !== null)
			? (gradeSources[0]?.error ?? null)
			: null
	);
</script>

{#snippet listSkeleton(rows: number)}
	<div class="space-y-4" aria-busy="true">
		{#each { length: rows }, index (index)}
			<div class="flex items-center gap-3">
				<Skeleton class="size-9 rounded-lg" />
				<div class="flex-1 space-y-1.5">
					<Skeleton class="h-3.5 w-3/4" />
					<Skeleton class="h-3 w-1/2" />
				</div>
			</div>
		{/each}
	</div>
{/snippet}

{#snippet shortSkeleton()}
	{@render listSkeleton(3)}
{/snippet}

{#if session.ready && !session.anyConnected}
	<Welcome />
{:else}
	<PageHeader
		title={firstName ? `Bonjour ${firstName}` : 'Accueil'}
		description={formatDay(today)}
	/>

	{#if session.ready && (!session.moodleConnected || !session.extranetConnected)}
		{@const missing = session.moodleConnected ? 'extranet' : 'moodle'}
		<div
			class="mb-5 flex flex-wrap items-center justify-between gap-4 rounded-card border border-border bg-surface px-5 py-4 shadow-card"
		>
			<p class="text-sm">
				{missing === 'moodle'
					? 'Connectez Moodle pour voir vos cours, devoirs et notifications.'
					: "Connectez l'extranet pour voir vos notes, absences et votre emploi du temps."}
			</p>
			<ServiceConnect service={missing} size="sm" />
		</div>
	{/if}

	<div class="grid gap-5 lg:grid-cols-3">
		<!-- Aujourd'hui -->
		<Card title="Aujourd'hui" class="lg:col-span-2">
			{#snippet actions()}
				<a
					href={resolve('/calendar')}
					class="text-[13px] font-medium text-primary hover:underline"
				>
					Calendrier
				</a>
			{/snippet}
			{#if todayEvents.data}
				{#if todayEvents.data.length === 0}
					<EmptyState
						icon={CalendarDays}
						title="Aucun cours aujourd'hui"
						description="Rien n'est prévu dans votre emploi du temps pour aujourd'hui."
						class="py-6"
					/>
				{:else}
					<ol class="space-y-1">
						{#each todayEvents.data as item (item.key)}
							{@const past = item.end.getTime() < Date.now()}
							{@const current = !past && item.start.getTime() <= Date.now()}
							<li
								class={[
									'flex items-center gap-4 rounded-control px-2 py-2',
									past && 'opacity-55',
									current && 'bg-primary-soft/50'
								]}
							>
								<span class="w-24 shrink-0 text-[13px] text-muted tabular-nums">
									{item.event.allDay
										? 'Journée'
										: `${formatTime(item.start)} – ${formatTime(item.end)}`}
								</span>
								<span
									class="h-8 w-1 shrink-0 rounded-full"
									style:background={item.color}
									aria-hidden="true"
								></span>
								<div class="min-w-0 flex-1">
									<p class="truncate text-sm font-medium">{item.event.title}</p>
									{#if item.event.location}
										<p
											class="flex items-center gap-1 truncate text-[13px] text-muted"
										>
											<MapPin size={12} aria-hidden="true" />{item.event
												.location}
										</p>
									{/if}
								</div>
								{#if current}<Badge variant="primary">En cours</Badge>{/if}
							</li>
						{/each}
					</ol>
				{/if}
			{:else if todayEvents.error}
				<ErrorState
					error={todayEvents.error}
					compact
					retrying={todayEvents.loading}
					onretry={() => void todayEvents.load()}
				/>
			{:else}
				{@render listSkeleton(3)}
			{/if}
		</Card>

		<!-- Prochaines échéances -->
		<Card title="Prochaines échéances">
			{#snippet actions()}
				{#if session.moodleConnected}
					<a
						href={resolve('/assignments')}
						class="text-[13px] font-medium text-primary hover:underline"
					>
						Tout voir
					</a>
				{/if}
			{/snippet}
			<ConnectGate
				service="moodle"
				compact
				description="Vos devoirs à rendre apparaîtront ici."
				loading={shortSkeleton}
			>
				{#if assignments.data}
					{#if upcoming.length === 0}
						<EmptyState
							icon={CircleCheckBig}
							title="Rien à rendre"
							description="Aucun devoir en attente."
							class="py-6"
						/>
					{:else}
						<ul class="space-y-3">
							{#each upcoming as assignment (assignment.id)}
								{@const due = parseDate(assignment.dueDate)}
								{@const soon =
									due !== null && due.getTime() - Date.now() < 48 * 3600_000}
								<li>
									<a
										href={resolve('/assignments')}
										class="block rounded-control px-2 py-1.5 hover:bg-surface-hover"
									>
										<p class="truncate text-sm font-medium">
											{assignment.name}
										</p>
										<p class="truncate text-[13px] text-muted">
											{#if due}
												<span class={soon ? 'font-medium text-danger' : ''}>
													{formatDue(due)}
												</span>
											{/if}
											{#if assignment.courseName}· {assignment.courseName}{/if}
										</p>
									</a>
								</li>
							{/each}
						</ul>
					{/if}
				{:else if assignments.error}
					<ErrorState
						error={assignments.error}
						service="moodle"
						compact
						retrying={assignments.loading}
						onretry={() => void assignments.load()}
					/>
				{:else}
					{@render listSkeleton(3)}
				{/if}
			</ConnectGate>
		</Card>

		<!-- Dernières notes -->
		<Card title="Dernières notes" class="lg:col-span-2">
			{#snippet actions()}
				{#if session.anyConnected}
					<a
						href={resolve('/grades')}
						class="text-[13px] font-medium text-primary hover:underline"
					>
						Toutes les notes
					</a>
				{/if}
			{/snippet}
			{#if !session.ready || gradesLoading}
				{@render listSkeleton(3)}
			{:else if gradesError}
				<ErrorState
					error={gradesError}
					compact
					onretry={() => {
						for (const source of gradeSources) void source.load();
					}}
				/>
			{:else if recentGrades.length === 0}
				<EmptyState
					icon={GraduationCap}
					title="Pas encore de notes"
					description="Vos dernières notes Moodle et extranet apparaîtront ici."
					class="py-6"
				/>
			{:else}
				<ul class="divide-y divide-border">
					{#each recentGrades as grade, index (`${grade.source}:${grade.id}:${index}`)}
						{@const on20 = gradeOn20(grade)}
						{@const tone = gradeTone(on20)}
						{@const date = parseDate(grade.gradedAt)}
						<li class="flex items-center gap-4 py-2.5">
							<div class="min-w-0 flex-1">
								<p class="truncate text-sm font-medium">{grade.itemName}</p>
								<p class="truncate text-[13px] text-muted">
									{grade.courseName}
									{#if date}· {formatShortDate(date)}{/if}
								</p>
							</div>
							<Badge>{grade.source === 'moodle' ? 'Moodle' : 'Extranet'}</Badge>
							<span
								class={[
									'w-24 text-right text-sm font-semibold tabular-nums',
									tone === 'danger' && 'text-danger',
									tone === 'success' && 'text-success-soft-foreground'
								]}
							>
								{displayGrade(grade)}
							</span>
						</li>
					{/each}
				</ul>
			{/if}
		</Card>

		<!-- Notifications non lues -->
		<Card title="Notifications">
			{#snippet actions()}
				{#if unread.length > 0}
					<Badge variant="primary">
						{unread.length} non lue{unread.length > 1 ? 's' : ''}
					</Badge>
				{/if}
			{/snippet}
			<ConnectGate
				service="moodle"
				compact
				description="Vos notifications Moodle apparaîtront ici."
				loading={shortSkeleton}
			>
				{#if notifications.data}
					{#if unread.length === 0}
						<EmptyState
							icon={Bell}
							title="Tout est lu"
							description="Aucune nouvelle notification."
							class="py-6"
						/>
					{:else}
						<ul class="space-y-1">
							{#each unread.slice(0, 5) as notification (notification.id)}
								{@const created = parseDate(notification.createdAt)}
								{@const preview = htmlToText(notification.message)}
								<li>
									<button
										type="button"
										class="block w-full rounded-control px-2 py-1.5 text-left hover:bg-surface-hover disabled:hover:bg-transparent"
										disabled={!notification.url}
										onclick={() => void openExternal(notification.url)}
									>
										<p class="line-clamp-2 text-sm font-medium">
											{notification.subject}
										</p>
										{#if preview}
											<p class="line-clamp-1 text-[13px] text-muted">
												{preview}
											</p>
										{/if}
										{#if created}
											<p class="text-[12px] text-muted">
												{formatRelative(created)}
											</p>
										{/if}
									</button>
								</li>
							{/each}
						</ul>
					{/if}
				{:else if notifications.error}
					<ErrorState
						error={notifications.error}
						service="moodle"
						compact
						retrying={notifications.loading}
						onretry={() => void notifications.load()}
					/>
				{:else}
					{@render listSkeleton(3)}
				{/if}
			</ConnectGate>
		</Card>
	</div>
{/if}
