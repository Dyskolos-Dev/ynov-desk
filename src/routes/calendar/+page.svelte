<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CalendarRange from '@lucide/svelte/icons/calendar-range';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import CircleAlert from '@lucide/svelte/icons/circle-alert';
	import Info from '@lucide/svelte/icons/info';
	import List from '@lucide/svelte/icons/list';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Rss from '@lucide/svelte/icons/rss';
	import { onMount } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';

	import {
		ApiError,
		listEvents,
		listIcalSubscriptions,
		refreshCalendars,
		toApiError
	} from '#lib/api/index.js';
	import type { CalendarEvent } from '#lib/api/types.js';
	import AgendaView from '#lib/components/calendar/AgendaView.svelte';
	import EventPopover from '#lib/components/calendar/EventPopover.svelte';
	import MonthView from '#lib/components/calendar/MonthView.svelte';
	import SubscriptionsDialog from '#lib/components/calendar/SubscriptionsDialog.svelte';
	import WeekView from '#lib/components/calendar/WeekView.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Button, Segmented, Skeleton, Spinner } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { toast } from '#lib/stores/toast.svelte.js';
	import {
		SOURCE_COLORS,
		SOURCE_LABELS,
		shiftCursor,
		toDisplayEvents,
		viewRange,
		type CalendarView,
		type DisplayEvent
	} from '#lib/utils/calendar.js';
	import { describeError } from '#lib/utils/errors.js';
	import {
		addDays,
		formatDate,
		formatMonth,
		formatShortDate,
		isSameDay
	} from '#lib/utils/format.js';
	import { Resource } from '#lib/utils/resource.svelte.js';

	const VIEW_STORAGE_KEY = 'ynov-desk:calendar-view';

	function storedView(): CalendarView {
		try {
			const value = localStorage.getItem(VIEW_STORAGE_KEY);
			if (value === 'week' || value === 'month' || value === 'agenda') return value;
		} catch {
			// Stockage indisponible : vue par défaut.
		}
		return 'week';
	}

	let view = $state<CalendarView>(storedView());
	let cursor = $state(new Date());

	function setView(value: CalendarView) {
		view = value;
		selected = null;
		try {
			localStorage.setItem(VIEW_STORAGE_KEY, value);
		} catch {
			// Sans conséquence : la vue ne sera pas mémorisée.
		}
	}

	const range = $derived(viewRange(view, cursor));

	// --- Événements de la période ----------------------------------------------

	let events = $state.raw<CalendarEvent[] | null>(null);
	let eventsError = $state.raw<ApiError | null>(null);
	let loading = $state(false);
	let generation = 0;
	/** Périodes déjà chargées : la navigation avant/arrière est instantanée. */
	const cache: Record<string, CalendarEvent[]> = {};

	async function loadEvents(from: Date, to: Date, force = false) {
		const key = `${from.toISOString()}/${to.toISOString()}`;
		const cached = cache[key];
		if (cached) events = cached;
		if (cached && !force) return;
		const current = ++generation;
		loading = true;
		try {
			const result = await listEvents(from, to);
			cache[key] = result;
			if (current !== generation) return;
			events = result;
			eventsError = null;
		} catch (error) {
			if (current !== generation) return;
			eventsError = toApiError('list_events', error);
			if (!cached) events = null;
		} finally {
			if (current === generation) loading = false;
		}
	}

	$effect(() => {
		void loadEvents(range.from, range.to);
	});

	function reloadEvents() {
		for (const key of Object.keys(cache)) delete cache[key];
		void loadEvents(range.from, range.to, true);
	}

	// Une connexion ou une déconnexion change les sources disponibles.
	let lastAuth = '';
	$effect(() => {
		const auth = String(session.moodleConnected);
		if (lastAuth && auth !== lastAuth) reloadEvents();
		lastAuth = auth;
	});

	// --- Abonnements iCal ------------------------------------------------------

	const subscriptions = new Resource('list_ical_subscriptions', listIcalSubscriptions);
	let subscriptionsOpen = $state(false);
	let refreshing = $state(false);

	onMount(() => {
		void subscriptions.load();
	});

	async function refresh() {
		refreshing = true;
		try {
			const status = await refreshCalendars();
			if (status.state === 'error') {
				toast.warning('Actualisation incomplète', {
					message: status.message ?? "Certains calendriers n'ont pas pu être mis à jour."
				});
			} else {
				toast.success('Calendriers à jour', {
					message:
						status.itemsTotal > 0
							? `Calendriers actualisés : ${status.itemsDone} / ${status.itemsTotal}.`
							: null
				});
			}
		} catch (error) {
			toast.error('Actualisation impossible', error);
		} finally {
			refreshing = false;
			void subscriptions.load();
			reloadEvents();
		}
	}

	// --- Filtres par source ----------------------------------------------------

	const hidden = new SvelteSet<string>();

	const legend = $derived([
		{ key: 'moodle', label: SOURCE_LABELS.moodle, color: SOURCE_COLORS.moodle },
		...(subscriptions.data ?? []).map((sub) => ({
			key: `ical:${sub.id}`,
			label: sub.name,
			color: sub.color
		}))
	]);

	function toggle(key: string) {
		if (hidden.has(key)) hidden.delete(key);
		else hidden.add(key);
	}

	const items = $derived(
		toDisplayEvents(events ?? [], subscriptions.data ?? []).filter(
			(item) => !hidden.has(item.filterKey)
		)
	);

	// --- Détails d'un événement -------------------------------------------------

	let selected = $state<{ item: DisplayEvent; anchor: HTMLElement } | null>(null);

	function select(item: DisplayEvent, anchor: HTMLElement) {
		selected = selected?.item.key === item.key ? null : { item, anchor };
	}

	// --- Navigation -------------------------------------------------------------

	function go(direction: 1 | -1) {
		selected = null;
		cursor = shiftCursor(view, cursor, direction);
	}

	function goToday() {
		selected = null;
		cursor = new Date();
	}

	const periodTitle = $derived.by(() => {
		if (view === 'month') return formatMonth(cursor);
		const last = addDays(range.to, -1);
		if (view === 'week' && range.from.getMonth() === last.getMonth()) {
			return `${range.from.getDate()} – ${formatDate(last)}`;
		}
		return `${formatShortDate(range.from)} – ${formatDate(last)}`;
	});

	const isCurrentPeriod = $derived(
		new Date() >= range.from &&
			new Date() < range.to &&
			(view !== 'agenda' || isSameDay(cursor, new Date()))
	);

	const views = [
		{ value: 'week' as const, label: 'Semaine', icon: CalendarRange },
		{ value: 'month' as const, label: 'Mois', icon: CalendarDays },
		{ value: 'agenda' as const, label: 'Liste', icon: List }
	];

	function onkeydown(event: KeyboardEvent) {
		// Touche déjà traitée (ex. flèches du sélecteur de vue) : rien à faire ici.
		if (event.defaultPrevented) return;
		const target = event.target as HTMLElement | null;
		if (target?.closest('input, textarea, select, dialog, [role="dialog"]')) return;
		if (event.ctrlKey || event.metaKey || event.altKey) return;
		if (event.key === 'ArrowLeft') go(-1);
		else if (event.key === 'ArrowRight') go(1);
		else if (event.key.toLowerCase() === 't') goToday();
	}
</script>

<svelte:window {onkeydown} />

<PageHeader title="Calendrier" description="Emploi du temps, échéances Moodle et abonnements iCal.">
	{#snippet actions()}
		<Button variant="ghost" size="sm" loading={refreshing} onclick={refresh}>
			{#if !refreshing}<RefreshCw size={14} aria-hidden="true" />{/if}
			Actualiser
		</Button>
		<Button variant="secondary" size="sm" onclick={() => (subscriptionsOpen = true)}>
			<Rss size={14} aria-hidden="true" />
			Abonnements iCal
		</Button>
	{/snippet}
</PageHeader>

<div class="mb-4 flex flex-wrap items-center gap-3">
	<div class="flex items-center gap-2">
		<Button
			variant="secondary"
			size="sm"
			disabled={isCurrentPeriod}
			onclick={goToday}
			aria-keyshortcuts="T"
		>
			Aujourd'hui
		</Button>
		<div
			class="inline-flex h-8 items-center divide-x divide-border overflow-hidden rounded-control border border-border bg-surface shadow-xs"
		>
			<button
				type="button"
				class="flex h-full w-8 items-center justify-center text-muted transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:-outline-offset-2"
				aria-label="Période précédente"
				aria-keyshortcuts="ArrowLeft"
				onclick={() => go(-1)}
			>
				<ChevronLeft size={16} aria-hidden="true" />
			</button>
			<button
				type="button"
				class="flex h-full w-8 items-center justify-center text-muted transition-colors hover:bg-surface-hover hover:text-foreground focus-visible:-outline-offset-2"
				aria-label="Période suivante"
				aria-keyshortcuts="ArrowRight"
				onclick={() => go(1)}
			>
				<ChevronRight size={16} aria-hidden="true" />
			</button>
		</div>
	</div>
	<h2 class="text-heading font-semibold tabular-nums first-letter:uppercase" aria-live="polite">
		{periodTitle}
	</h2>
	{#if loading && events !== null}
		<Spinner size="sm" class="text-muted" label="Chargement des événements" />
	{/if}
	<Segmented class="ml-auto" label="Affichage" options={views} value={view} onchange={setView} />
</div>

<div class="mb-4 flex flex-wrap items-center gap-2" role="group" aria-label="Sources affichées">
	{#each legend as entry (entry.key)}
		{@const visible = !hidden.has(entry.key)}
		<button
			type="button"
			aria-pressed={visible}
			onclick={() => toggle(entry.key)}
			class={[
				'flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs font-medium transition-colors',
				visible
					? 'border-border bg-surface text-foreground shadow-xs hover:bg-surface-hover'
					: 'border-dashed border-border-strong/60 text-muted line-through hover:text-foreground'
			]}
		>
			<span
				class="size-2 rounded-full"
				style:background={visible ? entry.color : 'transparent'}
				style:border="1.5px solid {entry.color}"
				aria-hidden="true"
			></span>
			{entry.label}
		</button>
	{/each}
</div>

{#if session.ready && !session.moodleConnected}
	<p
		class="mb-4 flex items-center gap-2.5 rounded-control border border-info/20 bg-info-soft px-4 py-2.5 text-caption text-info-soft-foreground"
	>
		<Info size={16} class="shrink-0" aria-hidden="true" />
		Connectez-vous à Moodle pour ajouter vos échéances. Vos abonnements iCal s'affichent déjà.
	</p>
{/if}

{#if eventsError}
	{@const error = describeError(eventsError)}
	<div
		class="mb-4 flex items-center gap-3 rounded-control border border-border bg-surface-muted px-4 py-2.5 text-caption"
		role={eventsError.kind === 'notImplemented' ? 'status' : 'alert'}
	>
		<CircleAlert
			size={16}
			class={[
				'shrink-0',
				eventsError.kind === 'notImplemented'
					? 'text-muted'
					: 'text-warning-soft-foreground'
			]}
			aria-hidden="true"
		/>
		<p class="min-w-0 flex-1">
			<span class="font-medium">{error.title}.</span>
			<span class="text-muted">{error.message}</span>
		</p>
		{#if error.retryable}
			<Button variant="secondary" size="sm" {loading} onclick={reloadEvents}>
				Réessayer
			</Button>
		{/if}
	</div>
{/if}

{#if events === null && loading}
	<div class="rounded-card border border-border bg-surface p-4 shadow-card" aria-busy="true">
		<div class="mb-4 grid grid-cols-7 gap-3">
			{#each { length: 7 }, index (index)}
				<Skeleton class="h-10 w-full" />
			{/each}
		</div>
		<Skeleton class="h-96 w-full" />
	</div>
{:else if view === 'week'}
	<WeekView start={range.from} {items} onselect={select} />
{:else if view === 'month'}
	<MonthView
		start={range.from}
		month={cursor.getMonth()}
		{items}
		onselect={select}
		onopenday={(day: Date) => {
			cursor = day;
			setView('week');
		}}
	/>
{:else}
	<AgendaView
		start={range.from}
		length={Math.round((range.to.getTime() - range.from.getTime()) / 86_400_000)}
		{items}
		onselect={select}
	/>
{/if}

{#if selected}
	<EventPopover
		item={selected.item}
		anchor={selected.anchor}
		subscriptions={subscriptions.data ?? []}
		onclose={() => (selected = null)}
	/>
{/if}

<SubscriptionsDialog
	open={subscriptionsOpen}
	onclose={() => (subscriptionsOpen = false)}
	{subscriptions}
	{refreshing}
	onrefresh={refresh}
	onchanged={reloadEvents}
/>
