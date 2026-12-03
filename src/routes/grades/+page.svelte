<script lang="ts">
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';

	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Card, EmptyState } from '#lib/components/ui/index.js';
</script>

<PageHeader
	title="Notes & absences"
	description="Vos notes Moodle et extranet, vos absences et vos retards."
/>

<Card>
	<EmptyState
		icon={GraduationCap}
		title="Vos notes et absences arrivent bientôt"
		description="Les notes publiées sur Moodle et l'extranet, ainsi que le suivi de vos absences, seront disponibles dans une prochaine version."
	/>
</Card>
