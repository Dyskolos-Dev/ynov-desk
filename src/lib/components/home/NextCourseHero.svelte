<script lang="ts">
	import CalendarCheck from '@lucide/svelte/icons/calendar-check';
	import MapPin from '@lucide/svelte/icons/map-pin';

	import { Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import type { DisplayEvent } from '#lib/utils/calendar.js';
	import { formatTime } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { countdownText, nextCourse } from '#lib/utils/today.js';

	interface Props {
		/** Événements d'aujourd'hui et de demain. */
		events: Resource<DisplayEvent[]>;
		/** Heure courante, rafraîchie par la page (compte à rebours). */
		now: Date;
	}

	let { events, now }: Props = $props();

	const next = $derived(events.data ? nextCourse(events.data, now) : null);
</script>

<Card title="Prochain cours">
	{#if events.data}
		{#if next}
			{@const { item, phase, day } = next}
			<div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:gap-5">
				<div class="flex min-w-0 flex-1 items-stretch gap-4">
					<span
						class="w-1.5 shrink-0 rounded-full"
						style:background={item.color}
						aria-hidden="true"
					></span>
					<div class="min-w-0 space-y-1">
						<p class="line-clamp-2 text-lg leading-snug font-semibold sm:text-xl">
							{item.event.title}
						</p>
						<p class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted">
							<span class="tabular-nums">
								{day === 'tomorrow' ? 'Demain, ' : ''}{formatTime(item.start)} – {formatTime(
									item.end
								)}
							</span>
							{#if item.event.location}
								<span class="flex min-w-0 items-center gap-1">
									<MapPin size={14} class="shrink-0" aria-hidden="true" />
									<span class="truncate">{item.event.location}</span>
								</span>
							{/if}
						</p>
					</div>
				</div>
				<p
					class={[
						'w-fit shrink-0 rounded-full px-3.5 py-1.5 text-sm font-semibold whitespace-nowrap',
						phase === 'current'
							? 'bg-primary-soft text-primary-soft-foreground'
							: 'bg-surface-muted text-foreground'
					]}
				>
					{countdownText(next, now)}
				</p>
			</div>
		{:else}
			<EmptyState
				icon={CalendarCheck}
				title="Plus de cours pour le moment"
				description="Aucun autre cours aujourd'hui ni demain dans votre emploi du temps."
				class="py-4"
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
			<Skeleton class="w-1.5 rounded-full" />
			<div class="min-w-0 flex-1 space-y-2">
				<Skeleton class="h-6 w-2/3" />
				<Skeleton class="h-4 w-1/2" />
			</div>
		</div>
	{/if}
</Card>
