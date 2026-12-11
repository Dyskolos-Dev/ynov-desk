<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import Globe from '@lucide/svelte/icons/globe';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import type { Snippet } from 'svelte';
	import { fade } from 'svelte/transition';

	import { resolve } from '$app/paths';
	import { IconChip, type ChipColor } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	import ServiceConnect from './ServiceConnect.svelte';
	import Signature from './Signature.svelte';

	/**
	 * Accueil sans Moodle connecté, dans l'esprit du site : la signature (logo, « Ynov Desktop »
	 * au dégradé, devise), puis une carte par source (rayon 32) avec son bouton en pilule.
	 */

	const moodleFeatures = [
		'Cours et fichiers synchronisés',
		'Devoirs et échéances',
		'Notifications et notes'
	];

	// Les sites intégrés (extranet, Hyperplanning, messagerie…) s'affichent tels quels dans
	// Ynov Desktop : pas de bouton de connexion ici, on se connecte sur le site lui-même.
	const siteFeatures = [
		"L'extranet, la messagerie, Teams et OneDrive dans l'application",
		'Vos notes sur Hyperplanning, et vos propres sites',
		"Connexion gardée d'un lancement à l'autre"
	];

	/** Lien en pilule, à l'allure du bouton secondaire du kit (fond de carte et trait). */
	const pillLink =
		'inline-flex h-11 items-center gap-2 rounded-pill border border-border-strong bg-surface px-5 text-[15px] font-semibold shadow-xs transition-colors hover:bg-surface-hover';
</script>

{#snippet card(
	id: string,
	name: string,
	Icon: LucideIcon,
	color: ChipColor,
	features: string[],
	footer: Snippet
)}
	<section
		class="flex flex-col rounded-card-xl bg-surface p-7 shadow-card"
		aria-labelledby="welcome-{id}"
	>
		<div class="flex items-center gap-3.5">
			<IconChip icon={Icon} {color} size="lg" />
			<h2 id="welcome-{id}" class="font-display text-[1.375rem] font-semibold tracking-tight">
				{name}
			</h2>
		</div>
		<ul class="mt-5 flex-1 space-y-2.5 text-[15px] text-muted">
			{#each features as feature (feature)}
				<li class="flex items-start gap-2.5">
					<CircleCheck
						size={17}
						class="mt-0.5 shrink-0 text-success"
						aria-hidden="true"
					/>
					{feature}
				</li>
			{/each}
		</ul>
		<div class="mt-7">{@render footer()}</div>
	</section>
{/snippet}

{#snippet moodleFooter()}
	{#if session.isConnected('moodle')}
		<p class="flex items-center justify-center gap-2 text-sm font-medium text-success">
			<CircleCheck size={16} aria-hidden="true" />
			Connecté
		</p>
	{:else}
		<ServiceConnect service="moodle" size="lg" />
	{/if}
{/snippet}

{#snippet sitesFooter()}
	<div class="flex flex-wrap items-center justify-center gap-2.5">
		<a href={resolve('/extranet')} class={pillLink}>
			Ouvrir l'extranet
			<ArrowRight size={16} aria-hidden="true" />
		</a>
		<a href={resolve('/grades')} class={pillLink}>Voir mes notes</a>
	</div>
{/snippet}

<div class="mx-auto max-w-3xl py-8" in:fade={{ duration: motion(150) }}>
	<div class="text-center">
		<Signature as="h1" tagline halo />
		<p class="mx-auto mt-4 max-w-xl text-[17px] leading-relaxed text-pretty text-muted">
			Vos cours, devoirs, notes et emploi du temps réunis dans une seule application.
			Connectez Moodle pour commencer.
		</p>
	</div>

	<div class="mt-12 grid gap-5 sm:grid-cols-2">
		{@render card('moodle', 'Moodle', BookOpen, 'green', moodleFeatures, moodleFooter)}
		{@render card('sites', "Sites de l'école", Globe, 'indigo', siteFeatures, sitesFooter)}
	</div>

	<div class="mt-10 space-y-2 text-center text-[13px] text-muted">
		<p class="flex items-center justify-center gap-1.5">
			<ShieldCheck size={14} aria-hidden="true" />
			Moodle se connecte avec votre compte Microsoft YNOV dans une fenêtre séparée ; les sites intégrés,
			directement sur leur page.
		</p>
		<p class="flex items-center justify-center gap-1.5">
			<CalendarDays size={14} aria-hidden="true" />
			Sans compte, vous pouvez déjà
			<a href={resolve('/calendar')} class="font-medium text-primary hover:underline">
				ajouter votre emploi du temps iCal
			</a>.
		</p>
	</div>
</div>
