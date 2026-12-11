<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import { scale } from 'svelte/transition';

	import { session } from '#lib/stores/session.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	import StepHeader from './StepHeader.svelte';

	/** Étape « Moodle » : la connexion se lance avec le bouton principal de l'assistant. */
	const features = [
		'Vos cours et leurs fichiers, synchronisés',
		'Les devoirs à rendre et leurs échéances',
		'Vos notes et les notifications Moodle'
	];

	const moodle = $derived(session.auth.moodle);
</script>

<div class="space-y-6">
	<StepHeader
		icon={BookOpen}
		color="green"
		title="Connecter Moodle"
		description="Une fenêtre de connexion YNOV (Microsoft) s'ouvre : connectez-vous, elle se ferme toute seule et Ynov Desktop récupère vos cours."
		optional
	/>

	<ul class="space-y-2.5">
		{#each features as feature (feature)}
			<li class="flex items-center gap-2.5 text-sm">
				<CircleCheck size={16} class="shrink-0 text-primary" aria-hidden="true" />
				{feature}
			</li>
		{/each}
	</ul>

	<div aria-live="polite">
		{#if moodle}
			<div
				class="flex items-center gap-3 rounded-control border border-success/30 bg-success-soft px-4 py-3 text-success-soft-foreground"
				in:scale={{ start: 0.92, duration: motion(260) }}
			>
				<CircleCheck size={22} aria-hidden="true" />
				<div class="min-w-0">
					<p class="text-sm font-semibold">Moodle est connecté</p>
					<p class="truncate text-caption">
						{moodle.fullName ?? moodle.username ?? 'Session enregistrée'}
					</p>
				</div>
			</div>
		{:else if session.pending === 'moodle'}
			<p
				class="flex items-center gap-2 rounded-control bg-info-soft px-4 py-3 text-caption text-info-soft-foreground"
			>
				<ExternalLink size={15} aria-hidden="true" />
				Terminez la connexion dans la fenêtre qui vient de s'ouvrir.
			</p>
		{/if}
	</div>
</div>
