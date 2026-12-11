<script lang="ts">
	import CalendarX from '@lucide/svelte/icons/calendar-x';

	import { Badge, EmptyState } from '#lib/components/ui/index.js';
	import { overlapsDay, type DisplayEvent } from '#lib/utils/calendar.js';
	import { addDays, formatDay, formatTimeRange, isSameDay } from '#lib/utils/format.js';

	interface Props {
		start: Date;
		/** Nombre de jours couverts. */
		length: number;
		items: DisplayEvent[];
		onselect: (item: DisplayEvent, anchor: HTMLElement) => void;
	}

	let { start, length, items, onselect }: Props = $props();

	const today = new Date();

	const days = $derived(
		Array.from({ length }, (_, index) => addDays(start, index))
			.map((day) => ({ day, events: items.filter((item) => overlapsDay(item, day)) }))
			.filter((entry) => entry.events.length > 0)
	);
</script>

{#if days.length === 0}
	<div class="rounded-card bg-surface shadow-card">
		<EmptyState
			tone="neutral"
			icon={CalendarX}
			title="Aucun événement"
			description="Rien de prévu sur cette période."
		/>
	</div>
{:else}
	<div class="space-y-6">
		{#each days as { day, events } (day.getTime())}
			{@const isToday = isSameDay(day, today)}
			<section aria-labelledby="agenda-{day.getTime()}">
				<h3
					id="agenda-{day.getTime()}"
					class={[
						'mb-2.5 flex items-center gap-2 font-display text-[15px] font-semibold tracking-tight',
						isToday ? 'text-foreground' : 'text-muted'
					]}
				>
					<span class="first-letter:uppercase">{formatDay(day)}</span>
					{#if isToday}<Badge variant="primary">Aujourd'hui</Badge>{/if}
				</h3>
				<!-- Cartes d'événement de la DA : barre de 6 px à la couleur de la source. -->
				<ul class="space-y-2.5">
					{#each events as item (item.key)}
						<li>
							<button
								type="button"
								class="flex w-full card-interactive items-stretch gap-4 rounded-card bg-surface px-4.5 py-4 text-left shadow-card"
								onclick={(event) => onselect(item, event.currentTarget)}
							>
								<span
									class="w-1.5 shrink-0 rounded-pill"
									style:background={item.color}
									aria-hidden="true"
								></span>
								<span class="flex min-w-0 flex-1 flex-col gap-1">
									<span class="truncate text-heading font-semibold">
										{item.event.title}
									</span>
									<span class="truncate text-sm text-muted tabular-nums">
										{formatTimeRange(
											item.start,
											item.end,
											item.event.allDay
										)}{item.event.location ? ` · ${item.event.location}` : ''}
									</span>
								</span>
							</button>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	</div>
{/if}
