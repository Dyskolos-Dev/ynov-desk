<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import Clock from '@lucide/svelte/icons/clock';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import MapPin from '@lucide/svelte/icons/map-pin';
	import X from '@lucide/svelte/icons/x';
	import { tick } from 'svelte';
	import { scale } from 'svelte/transition';

	import { resolve } from '$app/paths';
	import type { IcalSubscription } from '#lib/api/types.js';
	import { SOURCE_LABELS, type DisplayEvent } from '#lib/utils/calendar.js';
	import { formatDay, formatTimeRange, isSameDay } from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { motion } from '#lib/utils/motion.js';
	import { openExternal } from '#lib/utils/open.js';

	interface Props {
		item: DisplayEvent;
		/** Élément cliqué : le popover s'affiche à côté et lui rend le focus à la fermeture. */
		anchor: HTMLElement;
		subscriptions: IcalSubscription[];
		onclose: () => void;
	}

	let { item, anchor, subscriptions, onclose }: Props = $props();

	let popover: HTMLDivElement | undefined = $state();
	let position = $state({ top: 0, left: 0 });

	const WIDTH = 320;
	const MARGIN = 8;

	$effect(() => {
		// Repositionne à chaque changement d'événement ou d'ancre.
		void item;
		const rect = anchor.getBoundingClientRect();
		void tick().then(() => {
			const height = popover?.offsetHeight ?? 200;
			let left = rect.right + MARGIN;
			if (left + WIDTH > window.innerWidth - MARGIN) left = rect.left - WIDTH - MARGIN;
			left = Math.max(MARGIN, Math.min(left, window.innerWidth - WIDTH - MARGIN));
			let top = rect.top;
			top = Math.max(MARGIN, Math.min(top, window.innerHeight - height - MARGIN));
			position = { top, left };
			popover?.focus();
		});
	});

	$effect(() => {
		// Le défilement de la page déplace l'ancre : on ferme plutôt que de laisser flotter.
		const onScroll = (event: Event) => {
			if (event.target instanceof Node && popover?.contains(event.target)) return;
			onclose();
		};
		document.addEventListener('scroll', onScroll, true);
		return () => document.removeEventListener('scroll', onScroll, true);
	});

	function close() {
		onclose();
		anchor.focus();
	}

	function onWindowKeydown(event: KeyboardEvent) {
		if (event.key === 'Escape') {
			event.preventDefault();
			close();
		}
	}

	function onWindowPointerdown(event: PointerEvent) {
		const target = event.target as Node | null;
		if (target && (popover?.contains(target) || anchor.contains(target))) return;
		onclose();
	}

	const event = $derived(item.event);
	const description = $derived(htmlToText(event.description));
	const subscription = $derived(
		event.subscriptionId
			? subscriptions.find((sub) => sub.id === event.subscriptionId)
			: undefined
	);
	const sourceLabel = $derived(subscription?.name ?? SOURCE_LABELS[event.source]);
	const when = $derived(
		isSameDay(item.start, item.end) || event.allDay
			? `${formatDay(item.start)} · ${formatTimeRange(item.start, item.end, event.allDay)}`
			: formatTimeRange(item.start, item.end)
	);
</script>

<svelte:window onkeydown={onWindowKeydown} onpointerdown={onWindowPointerdown} onresize={onclose} />

<div
	bind:this={popover}
	role="dialog"
	aria-label={event.title}
	tabindex="-1"
	class="fixed z-40 overflow-hidden rounded-card-lg bg-surface-raised shadow-overlay ring-1 ring-black/5 outline-none dark:ring-white/10"
	style:top="{position.top}px"
	style:left="{position.left}px"
	style:width="{WIDTH}px"
	transition:scale={{ start: 0.97, duration: motion(120) }}
>
	<div class="p-5">
		<div class="flex items-start gap-3">
			<span
				class="w-1.5 shrink-0 self-stretch rounded-pill"
				style:background={item.color}
				aria-hidden="true"
			></span>
			<h3
				class="min-w-0 flex-1 font-display text-heading leading-snug font-semibold tracking-tight"
				data-selectable
			>
				{event.title}
			</h3>
			<button
				type="button"
				class="-m-0.5 shrink-0 rounded-full bg-surface-hover p-1.5 text-muted transition-colors hover:bg-border-strong hover:text-foreground"
				aria-label="Fermer"
				onclick={close}
			>
				<X size={14} aria-hidden="true" />
			</button>
		</div>

		<dl class="mt-4 space-y-2 text-sm">
			<div class="flex items-start gap-2">
				<dt class="sr-only">Quand</dt>
				<Clock size={15} class="mt-0.5 shrink-0 text-muted" aria-hidden="true" />
				<dd>{when}</dd>
			</div>
			{#if event.location}
				<div class="flex items-start gap-2">
					<dt class="sr-only">Lieu</dt>
					<MapPin size={15} class="mt-0.5 shrink-0 text-muted" aria-hidden="true" />
					<dd data-selectable>{event.location}</dd>
				</div>
			{/if}
			<div class="flex items-center gap-2">
				<dt class="sr-only">Source</dt>
				<span
					class="size-2.5 shrink-0 rounded-full"
					style:background={item.color}
					aria-hidden="true"
				></span>
				<dd class="text-muted">{sourceLabel}</dd>
			</div>
		</dl>

		{#if description}
			<p
				class="mt-4 max-h-40 overflow-y-auto rounded-control bg-surface-muted px-3.5 py-3 text-caption whitespace-pre-line text-muted"
				data-selectable
			>
				{description}
			</p>
		{/if}

		{#if event.url || event.courseId !== null}
			<div class="mt-4 flex flex-wrap gap-2">
				{#if event.courseId !== null}
					<a
						href={resolve('/courses/[id]', { id: String(event.courseId) })}
						class="inline-flex h-8 items-center gap-1.5 rounded-pill border border-border-strong bg-surface px-3.5 text-caption font-medium shadow-xs transition-colors hover:bg-surface-hover"
						onclick={onclose}
					>
						<BookOpen size={14} aria-hidden="true" />
						Voir le cours
					</a>
				{/if}
				{#if event.url}
					{@const url = event.url}
					<button
						type="button"
						class="inline-flex h-8 items-center gap-1.5 rounded-pill border border-border-strong bg-surface px-3.5 text-caption font-medium shadow-xs transition-colors hover:bg-surface-hover"
						onclick={() => void openExternal(url)}
					>
						<ExternalLink size={14} aria-hidden="true" />
						Ouvrir dans le navigateur
					</button>
				{/if}
			</div>
		{/if}
	</div>
</div>
