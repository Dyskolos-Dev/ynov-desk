<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import MapPin from '@lucide/svelte/icons/map-pin';
	import { untrack } from 'svelte';

	import { resolve } from '$app/paths';
	import { listEvents, listIcalSubscriptions } from '#lib/api/index.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import Welcome from '#lib/components/auth/Welcome.svelte';
	import DueThisWeekCard from '#lib/components/home/DueThisWeekCard.svelte';
	import LatestGradesCard from '#lib/components/home/LatestGradesCard.svelte';
	import NextCourseHero from '#lib/components/home/NextCourseHero.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { assignments, moodleGrades, notifications } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { overlapsDay, toDisplayEvents } from '#lib/utils/calendar.js';
	import {
		addDays,
		formatDay,
		formatRelative,
		formatTime,
		isSameDay,
		parseDate,
		startOfDay
	} from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal } from '#lib/utils/open.js';
	import { Resource } from '#lib/utils/resource.svelte.js';

	// Horloge de la page : fait avancer le compte à rebours et l'état « en cours » de la frise.
	let now = $state(new Date());

	// Aujourd'hui et demain (le « prochain cours » peut être celui de demain), toutes sources
	// confondues, y compris les abonnements iCal.
	const events = new Resource('list_events', async () => {
		const from = startOfDay(new Date());
		const [list, subscriptions] = await Promise.all([
			listEvents(from, addDays(from, 2)),
			listIcalSubscriptions().catch(() => [])
		]);
		return toDisplayEvents(list, subscriptions);
	});

	$effect(() => {
		const timer = setInterval(() => {
			const next = new Date();
			// Passage à un nouveau jour : on recharge la fenêtre aujourd'hui / demain.
			if (!isSameDay(now, next)) void events.load();
			now = next;
		}, 15_000);
		return () => clearInterval(timer);
	});

	$effect(() => {
		const ready = session.ready;
		const moodle = session.moodleConnected;
		untrack(() => {
			// Les sources du calendrier dépendent des connexions : rechargement à chaque changement.
			if (ready) void events.load();
			if (moodle) {
				void assignments.ensure(60_000);
				void moodleGrades.ensure(60_000);
				void notifications.ensure(60_000);
			}
		});
	});

	const todayEvents = $derived(
		events.data ? events.data.filter((item) => overlapsDay(item, startOfDay(now))) : null
	);

	const firstName = $derived(session.auth.moodle?.fullName?.split(' ')[0] ?? null);

	const unread = $derived((notifications.data ?? []).filter((item) => !item.read));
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

{#if session.ready && !session.moodleConnected}
	<Welcome />
{:else}
	<PageHeader
		title={firstName ? `Bonjour ${firstName}` : 'Accueil'}
		description={formatDay(now)}
	/>

	<div class="space-y-5">
		<NextCourseHero {events} {now} />

		<div class="grid gap-5 lg:grid-cols-3">
			<!-- Aujourd'hui : la frise du jour -->
			<Card title="Aujourd'hui" class="lg:col-span-2">
				{#snippet actions()}
					<a
						href={resolve('/calendar')}
						class="text-[13px] font-medium text-primary hover:underline"
					>
						Calendrier
					</a>
				{/snippet}
				{#if todayEvents}
					{#if todayEvents.length === 0}
						<EmptyState
							icon={CalendarDays}
							title="Aucun cours aujourd'hui"
							description="Rien n'est prévu dans votre emploi du temps pour aujourd'hui."
							class="py-6"
						/>
					{:else}
						<ol class="space-y-1">
							{#each todayEvents as item (item.key)}
								{@const past = item.end.getTime() <= now.getTime()}
								{@const current = !past && item.start.getTime() <= now.getTime()}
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
										<p class="truncate text-sm font-medium">
											{item.event.title}
										</p>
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
				{:else if events.error}
					<ErrorState
						error={events.error}
						compact
						retrying={events.loading}
						onretry={() => void events.load()}
					/>
				{:else}
					{@render listSkeleton(3)}
				{/if}
			</Card>

			<DueThisWeekCard {assignments} {now} />

			<LatestGradesCard grades={moodleGrades} {now} class="lg:col-span-2" />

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
	</div>
{/if}
