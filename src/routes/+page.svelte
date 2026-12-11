<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import { untrack } from 'svelte';

	import { listEvents, listIcalSubscriptions } from '#lib/api/index.js';
	import Welcome from '#lib/components/auth/Welcome.svelte';
	import DueThisWeekCard from '#lib/components/home/DueThisWeekCard.svelte';
	import LatestGradesCard from '#lib/components/home/LatestGradesCard.svelte';
	import NotificationsCard from '#lib/components/home/NotificationsCard.svelte';
	import type { SummaryItem } from '#lib/components/home/summary.js';
	import TodayHero from '#lib/components/home/TodayHero.svelte';
	import TodayScheduleCard from '#lib/components/home/TodayScheduleCard.svelte';
	import {
		assignments,
		courses,
		hyperplanningGrades,
		moodleGrades,
		notifications
	} from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { toDisplayEvents } from '#lib/utils/calendar.js';
	import { addDays, isSameDay, plural, startOfDay } from '#lib/utils/format.js';
	import { Resource } from '#lib/utils/resource.svelte.js';
	import { coursesOfDay, dueThisWeek } from '#lib/utils/today.js';

	// Horloge de la page : fait avancer le compte à rebours, la salutation et l'état « en cours ».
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
				// Les cours datent les notes Moodle sans date (filtre de l'année scolaire).
				void courses.ensure(60_000);
				void notifications.ensure(60_000);
			}
		});
	});

	// Dernières notes : celles d'Hyperplanning (relevé gardé en base, relu s'il date de plus de
	// 6 heures ; la vérification en arrière-plan le tient à jour), sinon celles de Moodle.
	const HYPERPLANNING_MAX_AGE_MS = 6 * 60 * 60_000;

	$effect(() => {
		const url = settings.current?.hyperplanningUrl ?? null;
		untrack(() => {
			if (url) void hyperplanningGrades.refreshIfStale(HYPERPLANNING_MAX_AGE_MS);
		});
	});

	const firstName = $derived(session.auth.moodle?.fullName?.split(' ')[0] ?? null);

	/** Pastilles de résumé sous la salutation, affichées dès que leur donnée est chargée. */
	const summary = $derived.by(() => {
		const items: SummaryItem[] = [];
		if (events.data) {
			const count = coursesOfDay(events.data, now).length;
			items.push({
				key: 'courses',
				icon: CalendarDays,
				label:
					count === 0
						? "Pas de cours aujourd'hui"
						: `${plural(count, 'cours', 'cours')} aujourd'hui`,
				route: '/calendar'
			});
		}
		if (session.moodleConnected && assignments.data) {
			const due = dueThisWeek(assignments.data, now);
			const overdue = due.filter((item) => item.overdue).length;
			const upcoming = due.length - overdue;
			if (overdue > 0) {
				items.push({
					key: 'overdue',
					icon: TriangleAlert,
					label: `${plural(overdue, 'devoir')} en retard`,
					route: '/assignments',
					tone: 'danger'
				});
			}
			items.push({
				key: 'due',
				icon: ClipboardList,
				label:
					upcoming === 0
						? 'Rien à rendre cette semaine'
						: `${plural(upcoming, 'devoir')} à rendre`,
				route: '/assignments'
			});
		}
		if (session.moodleConnected && notifications.data) {
			const unread = notifications.data.filter((item) => !item.read).length;
			if (unread > 0) {
				items.push({
					key: 'unread',
					icon: Bell,
					label: `${plural(unread, 'notification')} non lue${unread > 1 ? 's' : ''}`
				});
			}
		}
		return items;
	});
</script>

<svelte:head>
	<title>Accueil · Ynov Desktop</title>
</svelte:head>

{#if session.ready && !session.moodleConnected}
	<Welcome />
{:else}
	<div class="home @container space-y-8">
		<TodayHero {firstName} {now} {events} {summary} />

		<!--
			Grille : une colonne en fenêtre étroite, deux puis trois quand la place le permet.
			Comme la maquette du site, les cartes de cours sont à gauche et « Dernières notes » à
			droite. `grid-flow-row-dense` remonte les petites cartes dans les trous laissés par les
			grandes.
		-->
		<div
			class="cards grid grid-flow-row-dense items-start gap-5 @2xl:grid-cols-2 @4xl:grid-cols-3"
		>
			<TodayScheduleCard {events} {now} class="@2xl:col-span-2" />
			<LatestGradesCard
				grades={moodleGrades}
				{courses}
				hyperplanning={hyperplanningGrades.data}
				{now}
			/>
			<DueThisWeekCard {assignments} {now} class="@2xl:col-span-2" />
			<NotificationsCard {notifications} {now} />
		</div>
	</div>
{/if}

<style>
	/*
	 * Entrée en cascade : la salutation, le prochain cours puis les cartes glissent l'une après
	 * l'autre. Rien du tout si Windows demande de réduire les animations.
	 */
	@media (prefers-reduced-motion: no-preference) {
		.home :global([data-rise]),
		.cards > :global(*) {
			animation: home-rise 520ms cubic-bezier(0.16, 1, 0.3, 1) backwards;
			animation-delay: calc(var(--rise, 0) * 70ms);
		}

		.cards > :global(:nth-child(1)) {
			--rise: 4;
		}
		.cards > :global(:nth-child(2)) {
			--rise: 5;
		}
		.cards > :global(:nth-child(3)) {
			--rise: 6;
		}
		.cards > :global(:nth-child(4)) {
			--rise: 7;
		}
	}

	@keyframes -global-home-rise {
		from {
			opacity: 0;
			transform: translateY(12px);
		}
	}
</style>
