<script lang="ts">
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import CalendarClock from '@lucide/svelte/icons/calendar-clock';
	import Clock from '@lucide/svelte/icons/clock';
	import Coffee from '@lucide/svelte/icons/coffee';
	import MapPin from '@lucide/svelte/icons/map-pin';
	import PartyPopper from '@lucide/svelte/icons/party-popper';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import {
		Badge,
		EmptyState,
		ErrorState,
		IconChip,
		ProgressBar,
		Skeleton
	} from '#lib/components/ui/index.js';
	import type { DisplayEvent } from '#lib/utils/calendar.js';
	import { formatTime } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import {
		countdownParts,
		courseAfter,
		coursesOfDay,
		formatClock,
		isWeekend,
		nextCourse,
		progressPercent
	} from '#lib/utils/today.js';

	/**
	 * Carte du prochain cours, pièce maîtresse de l'accueil : grande carte (rayon 32) avec le
	 * halo doux de la DA, compte à rebours en Outfit et barre de 6 px de la couleur du cours.
	 */
	interface Props {
		/** Événements d'aujourd'hui et de demain. */
		events: Resource<DisplayEvent[]>;
		/** Heure courante, rafraîchie par la page (compte à rebours). */
		now: Date;
		class?: ClassValue;
	}

	let { events, now, class: className }: Props = $props();

	const id = $props.id();

	const next = $derived(events.data ? nextCourse(events.data, now) : null);
	const countdown = $derived(next ? countdownParts(next, now) : null);
	const after = $derived(events.data && next ? courseAfter(events.data, next) : null);
	const progress = $derived(next?.phase === 'current' ? progressPercent(next.item, now) : 0);
	const hadCoursesToday = $derived(
		events.data ? coursesOfDay(events.data, now).length > 0 : false
	);
</script>

<section
	class={['h-full rounded-card-xl bg-surface p-6 shadow-halo @lg:p-7', className]}
	aria-labelledby="{id}-title"
>
	<header class="mb-5 flex items-center justify-between gap-3">
		<div class="flex min-w-0 items-center gap-3">
			<IconChip icon={CalendarClock} color="blue" variant="solid" size="sm" />
			<h2 id="{id}-title" class="font-display text-heading font-semibold">Prochain cours</h2>
		</div>
		<div class="flex shrink-0 items-center gap-2">
			{#if next?.phase === 'current'}
				<Badge variant="primary" dot>En cours</Badge>
			{:else if next?.day === 'tomorrow'}
				<Badge>Demain</Badge>
			{/if}
			<a
				href={resolve('/calendar')}
				class="text-[13px] font-medium text-primary hover:underline"
			>
				Calendrier
			</a>
		</div>
	</header>

	{#if events.data}
		{#if next && countdown}
			{@const { item, phase } = next}
			<div class="flex items-stretch gap-4">
				<span
					class="w-1.5 shrink-0 rounded-pill"
					style:background={item.color}
					aria-hidden="true"
				></span>
				<div class="min-w-0 flex-1">
					<!-- Le compte à rebours : l'information que l'on vient chercher. -->
					<p class="text-caption font-medium text-muted">{countdown.lead}</p>
					<p
						class={[
							'mt-1 font-display text-5xl leading-none font-semibold tracking-[-0.035em] tabular-nums',
							phase === 'current' || next.day === 'today'
								? 'text-primary'
								: 'text-foreground'
						]}
					>
						{countdown.value}
					</p>
					{#if countdown.detail}
						<p class="mt-2 text-caption text-muted tabular-nums">{countdown.detail}</p>
					{/if}

					<h3
						class="mt-5 line-clamp-2 font-display text-[1.375rem] leading-snug font-semibold tracking-tight text-balance"
					>
						{item.event.title}
					</h3>
					<p
						class="mt-1.5 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted"
					>
						<span class="flex items-center gap-1.5 tabular-nums">
							<Clock size={14} class="shrink-0" aria-hidden="true" />
							{formatTime(item.start)} – {formatTime(item.end)}
						</span>
						{#if item.event.location}
							<span class="flex min-w-0 items-center gap-1.5">
								<MapPin size={14} class="shrink-0" aria-hidden="true" />
								<span class="truncate">{item.event.location}</span>
							</span>
						{/if}
					</p>

					{#if phase === 'current'}
						<div class="mt-5">
							<ProgressBar value={progress} label="Avancement du cours" gradient />
							<div
								class="mt-1.5 flex justify-between text-xs text-muted tabular-nums"
								aria-hidden="true"
							>
								<span>{formatTime(item.start)}</span>
								<span>{Math.round(progress)} %</span>
								<span>{formatTime(item.end)}</span>
							</div>
						</div>
					{/if}
				</div>
			</div>

			{#if after}
				<p
					class="mt-5 flex min-w-0 items-center gap-2 rounded-control bg-surface-muted px-3.5 py-2.5 text-caption text-muted"
				>
					<ArrowRight size={14} class="shrink-0" aria-hidden="true" />
					<span class="shrink-0">Ensuite :</span>
					<span class="truncate font-medium text-foreground">{after.event.title}</span>
					<span class="shrink-0 tabular-nums">à {formatClock(after.start)}</span>
				</p>
			{/if}
		{:else if hadCoursesToday}
			<EmptyState
				icon={PartyPopper}
				tone="success"
				title="Journée terminée, bien joué !"
				description="Tu as fini tes cours pour aujourd'hui et rien n'est prévu demain."
				class="py-6"
			/>
		{:else}
			<EmptyState
				icon={Coffee}
				title="Pas de cours aujourd'hui"
				description={isWeekend(now)
					? 'Ni demain : bon week-end, profite de ce temps libre !'
					: "Ni demain : profite de ce temps libre pour souffler ou prendre de l'avance."}
				class="py-6"
			/>
		{/if}
	{:else if events.error}
		<ErrorState
			error={events.error}
			compact
			retrying={events.loading}
			onretry={() => void events.load()}
		/>
	{:else}
		<div class="flex items-stretch gap-4" aria-busy="true">
			<Skeleton class="w-1.5 rounded-pill" />
			<div class="min-w-0 flex-1 space-y-3">
				<Skeleton class="h-3.5 w-24" />
				<Skeleton class="h-12 w-40" />
				<Skeleton class="mt-5 h-6 w-2/3" />
				<Skeleton class="h-4 w-1/2" />
			</div>
		</div>
	{/if}
</section>
