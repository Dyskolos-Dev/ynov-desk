<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import Coffee from '@lucide/svelte/icons/coffee';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import { Badge, EmptyState, ErrorState, IconChip, Skeleton } from '#lib/components/ui/index.js';
	import { overlapsDay, type DisplayEvent } from '#lib/utils/calendar.js';
	import { formatTime, startOfDay } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { isWeekend } from '#lib/utils/today.js';

	/**
	 * Cours du jour, comme la maquette « Aujourd'hui » du site : une carte par cours (rayon 18),
	 * barre verticale de 6 px de la couleur du cours, titre 16 px, horaire et salle en 14 px.
	 */
	interface Props {
		/** Événements d'aujourd'hui et de demain (seuls ceux d'aujourd'hui sont listés). */
		events: Resource<DisplayEvent[]>;
		now: Date;
		class?: ClassValue;
	}

	let { events, now, class: className }: Props = $props();

	const id = $props.id();

	const today = $derived(
		events.data ? events.data.filter((item) => overlapsDay(item, startOfDay(now))) : null
	);
</script>

<section class={['min-w-0', className]} aria-labelledby="{id}-title">
	<header class="mb-3 flex items-center justify-between gap-3 px-1">
		<div class="flex min-w-0 items-center gap-3">
			<IconChip icon={CalendarDays} color="violet" variant="solid" size="sm" />
			<h2 id="{id}-title" class="font-display text-[1.375rem] font-semibold tracking-tight">
				Aujourd'hui
			</h2>
		</div>
		<a href={resolve('/calendar')} class="text-[13px] font-medium text-primary hover:underline">
			Calendrier
		</a>
	</header>

	{#if today}
		{#if today.length === 0}
			<div class="rounded-card bg-surface shadow-card">
				<EmptyState
					icon={Coffee}
					title="Pas de cours aujourd'hui"
					description={isWeekend(now)
						? 'Bon week-end, repose-toi bien !'
						: "Ton emploi du temps est libre : profites-en pour souffler ou prendre de l'avance."}
					class="py-8"
				/>
			</div>
		{:else}
			<ol class="space-y-3">
				{#each today as item (item.key)}
					{@const past = item.end.getTime() <= now.getTime()}
					{@const current = !past && item.start.getTime() <= now.getTime()}
					<li
						class={[
							'flex items-stretch gap-4 rounded-card bg-surface px-4.5 py-4 shadow-card transition-opacity',
							current && 'ring-2 ring-primary/35',
							past && 'opacity-60'
						]}
						aria-current={current ? 'time' : undefined}
					>
						<span
							class="w-1.5 shrink-0 rounded-pill"
							style:background={item.color}
							aria-hidden="true"
						></span>
						<div class="flex min-w-0 flex-1 flex-col gap-1">
							<p class="truncate text-base font-semibold">{item.event.title}</p>
							<p class="truncate text-sm text-muted tabular-nums">
								{#if item.event.allDay}
									Toute la journée
								{:else}
									{formatTime(item.start)} – {formatTime(item.end)}
								{/if}
								{#if item.event.location}· {item.event.location}{/if}
							</p>
						</div>
						{#if current}
							<Badge variant="primary" dot class="self-center">En cours</Badge>
						{:else if past}
							<span class="self-center text-xs text-muted">Terminé</span>
						{/if}
					</li>
				{/each}
			</ol>
		{/if}
	{:else if events.error}
		<div class="rounded-card bg-surface p-5 shadow-card">
			<ErrorState
				error={events.error}
				compact
				retrying={events.loading}
				onretry={() => void events.load()}
			/>
		</div>
	{:else}
		<div class="space-y-3" aria-busy="true">
			{#each { length: 3 }, index (index)}
				<div
					class="flex items-stretch gap-4 rounded-card bg-surface px-4.5 py-4 shadow-card"
				>
					<Skeleton class="w-1.5 rounded-pill" />
					<div class="flex-1 space-y-2 py-0.5">
						<Skeleton class="h-4 w-2/3" />
						<Skeleton class="h-3.5 w-1/2" />
					</div>
				</div>
			{/each}
		</div>
	{/if}
</section>
