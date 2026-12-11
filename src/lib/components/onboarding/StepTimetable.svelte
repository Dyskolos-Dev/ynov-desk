<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CircleCheck from '@lucide/svelte/icons/circle-check';

	import type { IcalSubscription } from '#lib/api/types.js';

	import HowTo from './HowTo.svelte';
	import PasteField from './PasteField.svelte';
	import StepHeader from './StepHeader.svelte';

	/** Étape « Emploi du temps » : un abonnement iCal (export d'Hyperplanning, en général). */
	interface Props {
		url: string;
		error: string | null;
		/** Abonnements déjà ajoutés (assistant relancé, ou lien ajouté à cette étape). */
		subscriptions: IcalSubscription[];
		ontouch: () => void;
	}

	let { url = $bindable(), error, subscriptions, ontouch }: Props = $props();
</script>

<div class="space-y-6">
	<StepHeader
		icon={CalendarDays}
		color="blue"
		title="Votre emploi du temps"
		description="Ajoutez le lien iCal de votre emploi du temps : vos cours apparaissent dans le Calendrier et sur l'accueil, avec un rappel avant chacun."
		optional
	/>

	{#if subscriptions.length > 0}
		<ul class="space-y-1.5" aria-label="Emplois du temps déjà ajoutés">
			{#each subscriptions as subscription (subscription.id)}
				<li
					class="flex items-center gap-2 rounded-control bg-success-soft px-3 py-2 text-caption text-success-soft-foreground"
				>
					<CircleCheck size={15} aria-hidden="true" />
					<span class="truncate">Déjà ajouté : {subscription.name}</span>
				</li>
			{/each}
		</ul>
	{/if}

	<HowTo
		title="Où trouver ce lien ?"
		items={[
			{ text: 'Dans Hyperplanning (navigateur), ouvrez votre emploi du temps.' },
			{
				text: 'Cliquez sur le bouton d’export iCal (icône de calendrier, en haut de la page).'
			},
			{ text: 'Copiez le lien proposé :', keys: ['Ctrl+C'] },
			{ text: 'Collez-le ci-dessous avec « Coller » ou', keys: ['Ctrl+V'] }
		]}
	/>

	<PasteField
		label="Lien iCal"
		bind:value={url}
		{error}
		{ontouch}
		placeholder="https://…/ical/…ics"
		hint="Un lien webcal:// fonctionne aussi. D'autres calendriers s'ajoutent plus tard dans Calendrier."
	/>
</div>
