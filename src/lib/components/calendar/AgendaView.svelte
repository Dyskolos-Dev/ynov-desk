<script lang="ts">
	import CalendarX from '@lucide/svelte/icons/calendar-x';

	import { EmptyState } from '#lib/components/ui/index.js';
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
	<div class="rounded-card border border-border bg-surface shadow-card">
		<EmptyState
			icon={CalendarX}
			title="Aucun événement"
			description="Rien de prévu sur cette période."
		/>
	</div>
{:else}
	<div class="space-y-4">
		{#each days as { day, events } (day.getTime())}
			{@const isToday = isSameDay(day, today)}
			<section aria-labelledby="agenda-{day.getTime()}">
				<h3
					id="agenda-{day.getTime()}"
					class={['mb-2 text-sm font-semibold', isToday ? 'text-primary' : 'text-muted']}
				>
					{isToday ? "Aujourd'hui · " : ''}{formatDay(day)}
				</h3>
				<ul
					class="divide-y divide-border overflow-hidden rounded-card border border-border bg-surface shadow-card"
				>
					{#each events as item (item.key)}
						<li>
							<button
								type="button"
								class="flex w-full items-center gap-4 px-4 py-3 text-left hover:bg-surface-hover"
								onclick={(event) => onselect(item, event.currentTarget)}
							>
								<span
									class="h-9 w-1 shrink-0 rounded-full"
									style:background={item.color}
									aria-hidden="true"
								></span>
								<span class="w-32 shrink-0 text-[13px] text-muted tabular-nums">
									{formatTimeRange(item.start, item.end, item.event.allDay)}
								</span>
								<span class="min-w-0 flex-1">
									<span class="block truncate text-sm font-medium">
										{item.event.title}
									</span>
									{#if item.event.location}
										<span class="block truncate text-[13px] text-muted">
											{item.event.location}
										</span>
									{/if}
								</span>
							</button>
						</li>
					{/each}
				</ul>
			</section>
		{/each}
	</div>
{/if}
