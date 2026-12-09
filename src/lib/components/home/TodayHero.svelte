<script lang="ts" module>
	import type { LucideIcon } from '@lucide/svelte';

	/** Pastille de résumé sous la salutation : « 3 cours aujourd'hui », « 1 devoir en retard »… */
	export interface SummaryItem {
		key: string;
		icon: LucideIcon;
		label: string;
		/** Page ouverte au clic. */
		route?: '/calendar' | '/assignments';
		tone?: 'neutral' | 'danger';
	}
</script>

<script lang="ts">
	import MoonStar from '@lucide/svelte/icons/moon-star';
	import Sun from '@lucide/svelte/icons/sun';
	import Sunrise from '@lucide/svelte/icons/sunrise';
	import Sunset from '@lucide/svelte/icons/sunset';

	import { resolve } from '$app/paths';
	import type { DisplayEvent } from '#lib/utils/calendar.js';
	import { formatDay } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { greeting, type DayPeriod } from '#lib/utils/today.js';

	import NextCourseHero from './NextCourseHero.svelte';

	interface Props {
		/** Prénom de l'étudiant, s'il est connu. */
		firstName: string | null;
		now: Date;
		/** Événements d'aujourd'hui et de demain (prochain cours). */
		events: Resource<DisplayEvent[]>;
		summary: SummaryItem[];
	}

	let { firstName, now, events, summary }: Props = $props();

	const hello = $derived(greeting(now));

	const periodIcons: Record<DayPeriod, LucideIcon> = {
		morning: Sunrise,
		noon: Sun,
		afternoon: Sun,
		evening: Sunset,
		night: MoonStar
	};
	const PeriodIcon = $derived(periodIcons[hello.period]);

	const chip =
		'inline-flex items-center gap-1.5 rounded-full border px-3 py-1 text-caption font-medium shadow-xs backdrop-blur-sm transition-colors';
	const chipTones = {
		neutral: 'border-border bg-surface/75 text-foreground',
		danger: 'border-danger/25 bg-danger-soft text-danger-soft-foreground'
	};
</script>

<section
	class="hero @container relative isolate overflow-hidden rounded-2xl border border-border shadow-card"
>
	<!-- Fond : lavis et halos tirés de la couleur d'accent, trame de points discrète. -->
	<div class="pointer-events-none absolute inset-0 -z-10" aria-hidden="true">
		<div class="glow glow-a"></div>
		<div class="glow glow-b"></div>
		<div class="dots absolute inset-0"></div>
		<div class="sheen absolute inset-x-0 top-0 h-px"></div>
	</div>

	<div
		class="grid gap-6 p-6 @3xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] @3xl:items-center @3xl:gap-8 @3xl:p-8"
	>
		<div class="min-w-0">
			<p
				data-rise
				style:--rise="0"
				class="eyebrow flex items-center gap-1.5 text-primary-soft-foreground"
			>
				<PeriodIcon size={14} strokeWidth={2.25} aria-hidden="true" />
				{formatDay(now)}
			</p>
			<h1
				data-rise
				style:--rise="1"
				class="mt-3 font-display text-4xl leading-tight font-semibold tracking-tight text-balance"
			>
				{hello.hello}{#if firstName}&nbsp;<span class="text-primary">{firstName}</span>{/if}
			</h1>
			<p data-rise style:--rise="2" class="mt-2 text-base text-pretty text-muted">
				{hello.line} Voici ce qui t'attend.
			</p>

			<ul data-rise style:--rise="3" class="mt-6 flex min-h-7 flex-wrap gap-2">
				{#each summary as item (item.key)}
					{@const Icon = item.icon}
					<li>
						{#if item.route}
							<a
								href={resolve(item.route)}
								class={[
									chip,
									chipTones[item.tone ?? 'neutral'],
									'hover:border-border-strong/60'
								]}
							>
								<Icon size={14} aria-hidden="true" />
								{item.label}
							</a>
						{:else}
							<span class={[chip, chipTones[item.tone ?? 'neutral']]}>
								<Icon size={14} aria-hidden="true" />
								{item.label}
							</span>
						{/if}
					</li>
				{/each}
			</ul>
		</div>

		<div data-rise style:--rise="2" class="min-w-0">
			<NextCourseHero {events} {now} />
		</div>
	</div>
</section>

<style>
	.hero {
		background: linear-gradient(
			155deg,
			color-mix(in oklch, var(--primary-soft) 60%, var(--surface)) 0%,
			var(--surface) 62%
		);
	}

	.glow {
		position: absolute;
		border-radius: 9999px;
		filter: blur(72px);
	}

	/* Halo principal derrière la salutation, second halo en bas à droite. */
	.glow-a {
		top: -14rem;
		left: -10rem;
		width: 34rem;
		height: 30rem;
		background: color-mix(in oklch, var(--primary) 18%, transparent);
	}

	.glow-b {
		right: -8rem;
		bottom: -16rem;
		width: 30rem;
		height: 26rem;
		background: color-mix(in oklch, var(--ring) 14%, transparent);
	}

	:global(.dark) .glow-a {
		background: color-mix(in oklch, var(--primary) 24%, transparent);
	}

	:global(.dark) .glow-b {
		background: color-mix(in oklch, var(--ring) 18%, transparent);
	}

	.dots {
		background-image: radial-gradient(
			color-mix(in oklch, var(--foreground) 10%, transparent) 1px,
			transparent 1.5px
		);
		background-size: 18px 18px;
		mask-image: radial-gradient(ellipse 55% 75% at 100% 0%, black, transparent 75%);
	}

	/* Liseré lumineux en haut de la carte, couleur d'accent. */
	.sheen {
		background: linear-gradient(
			90deg,
			transparent,
			color-mix(in oklch, var(--primary) 45%, transparent),
			transparent
		);
	}
</style>
