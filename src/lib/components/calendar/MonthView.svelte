<script lang="ts">
	import { eventBackground, overlapsDay, type DisplayEvent } from '#lib/utils/calendar.js';
	import { addDays, formatDay, formatTime, isSameDay } from '#lib/utils/format.js';

	interface Props {
		/** Premier jour de la grille (lundi). */
		start: Date;
		/** Mois affiché (les jours des autres mois sont atténués). */
		month: number;
		items: DisplayEvent[];
		onselect: (item: DisplayEvent, anchor: HTMLElement) => void;
		/** Ouvre la vue semaine sur ce jour. */
		onopenday: (day: Date) => void;
	}

	let { start, month, items, onselect, onopenday }: Props = $props();

	const MAX_VISIBLE = 3;
	const today = new Date();
	const weekdays = ['Lun', 'Mar', 'Mer', 'Jeu', 'Ven', 'Sam', 'Dim'];

	const days = $derived(
		Array.from({ length: 42 }, (_, index) => {
			const day = addDays(start, index);
			return { day, events: items.filter((item) => overlapsDay(item, day)) };
		})
	);
</script>

<div class="overflow-hidden rounded-card bg-surface shadow-card">
	<div class="grid grid-cols-7 border-b border-border">
		{#each weekdays as weekday (weekday)}
			<div class="px-2 py-2.5 text-center eyebrow text-muted">
				{weekday}
			</div>
		{/each}
	</div>
	<div class="grid grid-cols-7 grid-rows-6">
		{#each days as { day, events }, index (day.getTime())}
			{@const inMonth = day.getMonth() === month}
			{@const isToday = isSameDay(day, today)}
			<div
				class={[
					'min-h-24 min-w-0 border-border p-1.5',
					index % 7 !== 0 && 'border-l',
					index >= 7 && 'border-t',
					!inMonth && 'bg-surface-muted/60'
				]}
			>
				<button
					type="button"
					class={[
						'mb-1 flex size-6 items-center justify-center rounded-full text-xs font-semibold tabular-nums transition-colors hover:bg-surface-hover',
						isToday &&
							'bg-primary text-primary-foreground shadow-halo-sm hover:bg-primary-hover',
						!inMonth && !isToday && 'text-muted'
					]}
					aria-label="{formatDay(day)} : voir la semaine"
					aria-current={isToday ? 'date' : undefined}
					onclick={() => onopenday(day)}
				>
					{day.getDate()}
				</button>
				<div class="space-y-0.5">
					{#each events.slice(0, MAX_VISIBLE) as item (item.key)}
						<button
							type="button"
							class="flex w-full items-center gap-1 truncate rounded-pill px-1.5 py-px text-left text-[11px] transition-[filter] hover:brightness-95 dark:hover:brightness-110"
							style:background={eventBackground(item.color, 20)}
							onclick={(event) => onselect(item, event.currentTarget)}
						>
							<span
								class="size-1.5 shrink-0 rounded-full"
								style:background={item.color}
							></span>
							{#if !item.event.allDay}
								<span class="shrink-0 tabular-nums">
									{formatTime(item.start)}
								</span>
							{/if}
							<span class="truncate font-medium">{item.event.title}</span>
						</button>
					{/each}
					{#if events.length > MAX_VISIBLE}
						<button
							type="button"
							class="w-full rounded-pill px-1.5 text-left text-[11px] font-medium text-muted hover:bg-surface-hover hover:text-foreground"
							onclick={() => onopenday(day)}
						>
							+ {events.length - MAX_VISIBLE} autre{events.length - MAX_VISIBLE > 1
								? 's'
								: ''}
						</button>
					{/if}
				</div>
			</div>
		{/each}
	</div>
</div>
