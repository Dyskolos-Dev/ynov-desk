<script lang="ts">
	import Coffee from '@lucide/svelte/icons/coffee';
	import MapPin from '@lucide/svelte/icons/map-pin';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { overlapsDay, type DisplayEvent } from '#lib/utils/calendar.js';
	import { formatTime, startOfDay } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { isWeekend } from '#lib/utils/today.js';

	interface Props {
		/** Événements d'aujourd'hui et de demain (seuls ceux d'aujourd'hui sont listés). */
		events: Resource<DisplayEvent[]>;
		now: Date;
		class?: ClassValue;
	}

	let { events, now, class: className }: Props = $props();

	const today = $derived(
		events.data ? events.data.filter((item) => overlapsDay(item, startOfDay(now))) : null
	);
</script>

<Card title="Aujourd'hui" class={className}>
	{#snippet actions()}
		<a href={resolve('/calendar')} class="text-[13px] font-medium text-primary hover:underline">
			Calendrier
		</a>
	{/snippet}
	{#if today}
		{#if today.length === 0}
			<EmptyState
				icon={Coffee}
				title="Pas de cours aujourd'hui"
				description={isWeekend(now)
					? 'Bon week-end, repose-toi bien !'
					: "Ton emploi du temps est libre : profites-en pour souffler ou prendre de l'avance."}
				class="py-6"
			/>
		{:else}
			<!-- Frise : heures à gauche, rail vertical, cours à droite. -->
			<ol
				class="relative before:absolute before:top-5 before:bottom-5 before:left-21.5 before:w-px before:-translate-x-1/2 before:bg-border"
			>
				{#each today as item (item.key)}
					{@const past = item.end.getTime() <= now.getTime()}
					{@const current = !past && item.start.getTime() <= now.getTime()}
					<li
						class={[
							'relative flex items-center gap-4 rounded-control px-2 py-2.5 transition-colors',
							current && 'bg-primary-soft/60'
						]}
						aria-current={current ? 'time' : undefined}
					>
						<span
							class={[
								'w-14 shrink-0 text-right tabular-nums',
								past && 'opacity-55'
							]}
						>
							{#if item.event.allDay}
								<span class="block text-caption font-medium">Journée</span>
							{:else}
								<span class="block text-sm leading-tight font-semibold">
									{formatTime(item.start)}
								</span>
								<span class="block text-xs text-muted">{formatTime(item.end)}</span>
							{/if}
						</span>
						<span class="relative flex w-3 shrink-0 justify-center" aria-hidden="true">
							{#if current}
								<span
									class="absolute size-3 animate-ping rounded-full opacity-40"
									style:background={item.color}
								></span>
							{/if}
							<span
								class={[
									'relative size-3 rounded-full ring-4',
									current ? 'ring-primary-soft' : 'ring-surface',
									past && 'opacity-45'
								]}
								style:background={item.color}
							></span>
						</span>
						<div class={['min-w-0 flex-1', past && 'opacity-55']}>
							<p class="truncate text-sm font-medium">{item.event.title}</p>
							{#if item.event.location}
								<p class="flex items-center gap-1 truncate text-[13px] text-muted">
									<MapPin size={12} class="shrink-0" aria-hidden="true" />
									<span class="truncate">{item.event.location}</span>
								</p>
							{/if}
						</div>
						{#if current}
							<Badge variant="primary" dot>En cours</Badge>
						{:else if past}
							<span class="text-xs text-muted">Terminé</span>
						{/if}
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
		<div class="space-y-4" aria-busy="true">
			{#each { length: 3 }, index (index)}
				<div class="flex items-center gap-4 px-2">
					<div class="w-14 space-y-1.5">
						<Skeleton class="ml-auto h-3.5 w-10" />
						<Skeleton class="ml-auto h-3 w-8" />
					</div>
					<Skeleton class="size-3 rounded-full" />
					<div class="flex-1 space-y-1.5">
						<Skeleton class="h-3.5 w-3/4" />
						<Skeleton class="h-3 w-1/2" />
					</div>
				</div>
			{/each}
		</div>
	{/if}
</Card>
