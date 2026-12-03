<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import Globe from '@lucide/svelte/icons/globe';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import type { Snippet } from 'svelte';
	import { fade } from 'svelte/transition';

	import { resolve } from '$app/paths';
	import { session } from '#lib/stores/session.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	import ServiceConnect from './ServiceConnect.svelte';

	const moodleFeatures = [
		'Cours et fichiers synchronisés',
		'Devoirs et échéances',
		'Notifications et notes'
	];

	// L'extranet et Hyperplanning s'affichent tels quels dans Ynov Desk : pas de bouton de
	// connexion ici, on se connecte sur le site lui-même.
	const siteFeatures = [
		"L'extranet YNOV affiché dans l'application",
		'Vos notes sur Hyperplanning',
		"Connexion gardée d'un lancement à l'autre"
	];
</script>

{#snippet card(id: string, name: string, Icon: LucideIcon, features: string[], footer: Snippet)}
	<section
		class="flex flex-col rounded-card border border-border bg-surface p-6 shadow-card"
		aria-labelledby="welcome-{id}"
	>
		<div class="flex items-center gap-3">
			<div
				class="flex size-10 items-center justify-center rounded-xl bg-primary-soft text-primary-soft-foreground"
			>
				<Icon size={20} aria-hidden="true" />
			</div>
			<h2 id="welcome-{id}" class="text-base font-semibold">{name}</h2>
		</div>
		<ul class="mt-4 flex-1 space-y-2 text-sm text-muted">
			{#each features as feature (feature)}
				<li class="flex items-center gap-2">
					<CircleCheck size={15} class="shrink-0 text-success" aria-hidden="true" />
					{feature}
				</li>
			{/each}
		</ul>
		<div class="mt-6">{@render footer()}</div>
	</section>
{/snippet}

{#snippet moodleFooter()}
	{#if session.isConnected('moodle')}
		<p class="flex items-center justify-center gap-2 text-sm font-medium text-success">
			<CircleCheck size={16} aria-hidden="true" />
			Connecté
		</p>
	{:else}
		<ServiceConnect service="moodle" />
	{/if}
{/snippet}

{#snippet sitesFooter()}
	<div class="flex flex-wrap items-center justify-center gap-2">
		<a
			href={resolve('/extranet')}
			class="inline-flex h-9 items-center gap-2 rounded-control border border-border bg-surface px-4 text-sm font-medium shadow-card transition-colors hover:bg-surface-hover"
		>
			Ouvrir l'extranet
		</a>
		<a
			href={resolve('/grades')}
			class="inline-flex h-9 items-center gap-2 rounded-control border border-border bg-surface px-4 text-sm font-medium shadow-card transition-colors hover:bg-surface-hover"
		>
			Voir mes notes
		</a>
	</div>
{/snippet}

<div class="mx-auto max-w-3xl py-6" in:fade={{ duration: motion(150) }}>
	<div class="text-center">
		<div
			class="mx-auto mb-5 flex size-14 items-center justify-center rounded-2xl bg-primary text-primary-foreground shadow-raised"
			aria-hidden="true"
		>
			<span class="font-display text-2xl font-bold">Y</span>
		</div>
		<h1 class="font-display text-3xl font-semibold tracking-tight">Bienvenue sur Ynov Desk</h1>
		<p class="mx-auto mt-2 max-w-xl text-[15px] text-muted">
			Vos cours, devoirs, notes et emploi du temps réunis dans une seule application.
			Connectez Moodle pour commencer.
		</p>
	</div>

	<div class="mt-10 grid gap-5 sm:grid-cols-2">
		{@render card('moodle', 'Moodle', BookOpen, moodleFeatures, moodleFooter)}
		{@render card('sites', 'Extranet et notes', Globe, siteFeatures, sitesFooter)}
	</div>

	<div class="mt-8 space-y-2 text-center text-[13px] text-muted">
		<p class="flex items-center justify-center gap-1.5">
			<ShieldCheck size={14} aria-hidden="true" />
			Moodle se connecte avec votre compte Microsoft YNOV dans une fenêtre séparée ; l'extranet
			et Hyperplanning, directement sur leur page.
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
