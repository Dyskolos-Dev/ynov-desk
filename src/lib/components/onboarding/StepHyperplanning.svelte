<script lang="ts">
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';

	import HowTo from './HowTo.svelte';
	import PasteField from './PasteField.svelte';
	import StepHeader from './StepHeader.svelte';

	/** Étape « Hyperplanning » : l'adresse de la page des notes, copiée depuis le navigateur. */
	interface Props {
		url: string;
		error: string | null;
		ontouch: () => void;
	}

	let { url = $bindable(), error, ontouch }: Props = $props();
</script>

<div class="space-y-6">
	<StepHeader
		icon={GraduationCap}
		color="blue"
		title="Votre lien Hyperplanning"
		description="Chaque étudiant a sa propre adresse Hyperplanning. Collez-la ici : la rubrique Notes l'ouvrira directement dans Ynov Desktop."
		optional
	/>

	<HowTo
		title="Où trouver ce lien ?"
		items={[
			{ text: 'Ouvrez Hyperplanning dans votre navigateur (Chrome, Edge…).' },
			{ text: 'Connectez-vous avec votre compte YNOV.' },
			{ text: "Copiez le lien de la barre d'adresse :", keys: ['Ctrl+L', 'Ctrl+C'] },
			{ text: 'Collez-le ci-dessous avec « Coller » ou', keys: ['Ctrl+V'] }
		]}
	/>

	<PasteField
		label="Lien Hyperplanning"
		bind:value={url}
		{error}
		{ontouch}
		placeholder="https://…index-education.net/hp/etudiant"
		hint="Il commence par https:// et se termine souvent par /etudiant."
	/>
</div>
