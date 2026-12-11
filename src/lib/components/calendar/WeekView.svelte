<script lang="ts">
	import { onMount } from 'svelte';

	import {
		eventBackground,
		layoutDay,
		overlapsDay,
		type DisplayEvent
	} from '#lib/utils/calendar.js';
	import {
		addDays,
		formatTime,
		formatTimeRange,
		isSameDay,
		startOfDay
	} from '#lib/utils/format.js';

	interface Props {
		/** Lundi de la semaine affichée. */
		start: Date;
		items: DisplayEvent[];
		onselect: (item: DisplayEvent, anchor: HTMLElement) => void;
	}

	let { start, items, onselect }: Props = $props();

	const HOUR_HEIGHT = 48;
	const dayFormat = new Intl.DateTimeFormat('fr-FR', { weekday: 'short' });

	let now = $state(new Date());
	onMount(() => {
		const timer = setInterval(() => (now = new Date()), 60_000);
		return () => clearInterval(timer);
	});

	const days = $derived(Array.from({ length: 7 }, (_, index) => addDays(start, index)));

	const allDay = $derived(
		items.filter(
			(item) =>
				item.event.allDay || item.end.getTime() - item.start.getTime() >= 24 * 3600_000
		)
	);
	const timed = $derived(items.filter((item) => !allDay.includes(item)));

	/** Plage horaire affichée : 8 h – 20 h, élargie aux événements de la semaine. */
	const hours = $derived.by(() => {
		let first = 8;
		let last = 20;
		for (const item of timed) {
			const lastMoment = new Date(item.end.getTime() - 1);
			if (!isSameDay(item.start, lastMoment)) {
				// Événement à cheval sur minuit : toute la journée est affichée.
				return { first: 0, last: 24 };
			}
			first = Math.min(first, item.start.getHours());
			last = Math.max(last, lastMoment.getHours() + 1);
		}
		return { first, last: Math.min(24, last) };
	});

	const columns = $derived(
		days.map((day) => ({
			day,
			allDay: allDay.filter((item) => overlapsDay(item, day)),
			events: layoutDay(
				timed.filter((item) => overlapsDay(item, day)),
				startOfDay(day)
			)
		}))
	);

	const hasAllDay = $derived(columns.some((column) => column.allDay.length > 0));
	const nowMinutes = $derived(now.getHours() * 60 + now.getMinutes());
	const showNow = $derived(
		days.some((day) => isSameDay(day, now)) &&
			nowMinutes >= hours.first * 60 &&
			nowMinutes <= hours.last * 60
	);

	const top = (minutes: number) => ((minutes - hours.first * 60) / 60) * HOUR_HEIGHT;
</script>

<!-- Fenêtre étroite : la semaine défile horizontalement plutôt que d'écraser ses colonnes. -->
<div class="overflow-hidden rounded-card bg-surface shadow-card">
	<div class="overflow-x-auto">
		<div class="min-w-[38rem]">
			<!-- En-têtes des jours -->
			<div class="grid grid-cols-[3.5rem_repeat(7,minmax(0,1fr))] border-b border-border">
				<div></div>
				{#each days as day (day.getTime())}
					{@const today = isSameDay(day, now)}
					<div
						class={[
							'border-l border-border px-2 py-2.5 text-center',
							today && 'bg-primary-soft/40'
						]}
					>
						<p
							class={[
								'eyebrow',
								today ? 'text-primary-soft-foreground' : 'text-muted'
							]}
						>
							{dayFormat.format(day)}
						</p>
						<p
							class={[
								'mx-auto mt-1 flex size-8 items-center justify-center rounded-full font-display text-base font-semibold tabular-nums',
								today && 'bg-primary text-primary-foreground shadow-halo-sm'
							]}
							aria-current={today ? 'date' : undefined}
						>
							{day.getDate()}
						</p>
					</div>
				{/each}
			</div>

			{#if hasAllDay}
				<div class="grid grid-cols-[3.5rem_repeat(7,minmax(0,1fr))] border-b border-border">
					<div class="px-1 py-2 text-right text-[10px] font-medium text-muted">
						Journée
					</div>
					{#each columns as column (column.day.getTime())}
						<div class="min-w-0 space-y-1 border-l border-border p-1">
							{#each column.allDay as item (item.key)}
								<button
									type="button"
									class="flex w-full items-center gap-1.5 rounded-chip py-1 pr-1.5 pl-1 text-left text-xs font-medium transition-[filter] hover:brightness-95 dark:hover:brightness-110"
									style:background={eventBackground(item.color, 22)}
									onclick={(event) => onselect(item, event.currentTarget)}
								>
									<span
										class="w-1 shrink-0 self-stretch rounded-pill"
										style:background={item.color}
										aria-hidden="true"
									></span>
									<span class="truncate">{item.event.title}</span>
								</button>
							{/each}
						</div>
					{/each}
				</div>
			{/if}

			<!-- Grille horaire -->
			<div class="grid grid-cols-[3.5rem_repeat(7,minmax(0,1fr))]">
				<div class="relative" style:height="{(hours.last - hours.first) * HOUR_HEIGHT}px">
					{#each { length: hours.last - hours.first }, index (index)}
						<span
							class={[
								'absolute right-2 text-[11px] font-medium text-muted tabular-nums',
								index === 0 ? 'translate-y-0.5' : '-translate-y-1/2'
							]}
							style:top="{index * HOUR_HEIGHT}px"
						>
							{`${String(hours.first + index).padStart(2, '0')}:00`}
						</span>
					{/each}
				</div>
				{#each columns as column (column.day.getTime())}
					{@const today = isSameDay(column.day, now)}
					<div
						class={['relative border-l border-border', today && 'bg-primary-soft/40']}
						style:height="{(hours.last - hours.first) * HOUR_HEIGHT}px"
					>
						{#each { length: hours.last - hours.first }, index (index)}
							<div
								class="absolute inset-x-0 border-t border-border/70"
								style:top="{index * HOUR_HEIGHT}px"
							></div>
						{/each}

						{#each column.events as positioned (positioned.item.key)}
							{@const item = positioned.item}
							{@const height = Math.max(
								20,
								((positioned.endMinutes - positioned.startMinutes) / 60) *
									HOUR_HEIGHT -
									2
							)}
							<button
								type="button"
								class="absolute flex gap-1.5 overflow-hidden rounded-chip py-1 pr-1.5 pl-1 text-left text-xs leading-tight shadow-xs transition-shadow hover:z-10 hover:shadow-raised focus-visible:z-10"
								style:top="{top(positioned.startMinutes) + 1}px"
								style:height="{height}px"
								style:left="calc({(positioned.lane / positioned.lanes) * 100}% +
								2px)"
								style:width="calc({100 / positioned.lanes}% - 4px)"
								style:background={eventBackground(item.color)}
								onclick={(event) => onselect(item, event.currentTarget)}
								aria-label="{item.event.title}, {formatTimeRange(
									item.start,
									item.end
								)}{item.event.location ? `, ${item.event.location}` : ''}"
							>
								<span
									class="w-1 shrink-0 self-stretch rounded-pill"
									style:background={item.color}
									aria-hidden="true"
								></span>
								<span class="flex min-w-0 flex-1 flex-col">
									<span class="truncate font-semibold">{item.event.title}</span>
									{#if height > 34}
										<span class="truncate text-foreground/70 tabular-nums">
											{formatTime(item.start)}{item.event.location
												? ` · ${item.event.location}`
												: ''}
										</span>
									{/if}
								</span>
							</button>
						{/each}

						{#if today && showNow}
							<div
								class="pointer-events-none absolute inset-x-0 z-20 h-0.5 bg-danger"
								style:top="{top(nowMinutes)}px"
								aria-hidden="true"
							>
								<span
									class="absolute -top-[3px] -left-1 size-2 rounded-full bg-danger"
								></span>
							</div>
						{/if}
					</div>
				{/each}
			</div>
		</div>
	</div>
</div>
