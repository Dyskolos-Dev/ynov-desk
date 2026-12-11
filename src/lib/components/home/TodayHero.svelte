<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import MoonStar from '@lucide/svelte/icons/moon-star';
	import Sun from '@lucide/svelte/icons/sun';
	import Sunrise from '@lucide/svelte/icons/sunrise';
	import Sunset from '@lucide/svelte/icons/sunset';

	import { resolve } from '$app/paths';
	import { IconChip } from '#lib/components/ui/index.js';
	import type { DisplayEvent } from '#lib/utils/calendar.js';
	import { formatDay } from '#lib/utils/format.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { greeting, type DayPeriod } from '#lib/utils/today.js';

	import NextCourseHero from './NextCourseHero.svelte';
	import type { SummaryItem } from './summary.js';

	/**
	 * En-tête de l'accueil, dans l'esprit du site : la date avec la pastille orange de la rubrique
	 * « Aujourd'hui », une grande salutation en Outfit (le prénom au dégradé du logo), les
	 * pastilles de résumé, et la carte du prochain cours, mise en avant par un halo.
	 */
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

	// Pastilles en pilule, cartes posées sur le fond comme les boutons secondaires du site.
	const chip =
		'inline-flex h-8 items-center gap-1.5 rounded-pill px-3.5 text-caption font-medium transition-[background-color,box-shadow] duration-150';
	const chipTones = {
		neutral: 'bg-surface text-foreground shadow-card',
		danger: 'bg-danger-soft text-danger-soft-foreground'
	};
</script>

<section
	class="@container grid gap-6 @3xl:grid-cols-[minmax(0,5fr)_minmax(0,7fr)] @3xl:items-center @3xl:gap-8"
>
	<div class="min-w-0 py-1">
		<p
			data-rise
			style:--rise="0"
			class="flex items-center gap-2.5 text-sm font-medium text-muted"
		>
			<IconChip icon={PeriodIcon} color="orange" variant="solid" size="sm" />
			<span>
				<span class="font-semibold text-foreground">Aujourd'hui</span> · {formatDay(now)}
			</span>
		</p>
		<h1
			data-rise
			style:--rise="1"
			class="mt-4 font-display text-[2.5rem] leading-[1.05] font-semibold tracking-[-0.035em] text-balance @lg:text-5xl @lg:leading-[1.02]"
		>
			{hello.hello}{#if firstName},<br /><span class="text-gradient-brand">
					{firstName}.
				</span>{/if}
		</h1>
		<p
			data-rise
			style:--rise="2"
			class="mt-3 text-[17px] leading-relaxed text-pretty text-muted"
		>
			{hello.line} Voici ce qui t'attend.
		</p>

		<ul data-rise style:--rise="3" class="mt-6 flex min-h-8 flex-wrap gap-2">
			{#each summary as item (item.key)}
				{@const Icon = item.icon}
				<li>
					{#if item.route}
						<a
							href={resolve(item.route)}
							class={[
								chip,
								chipTones[item.tone ?? 'neutral'],
								(item.tone ?? 'neutral') === 'neutral'
									? 'hover:shadow-raised'
									: 'hover:bg-danger/15'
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
</section>
