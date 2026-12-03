<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';

	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Card, EmptyState } from '#lib/components/ui/index.js';
</script>

<PageHeader
	title="Calendrier"
	description="Emploi du temps, échéances Moodle et calendriers iCal réunis."
/>

<Card>
	<EmptyState
		icon={CalendarDays}
		title="Votre calendrier arrive bientôt"
		description="L'emploi du temps de l'extranet, les échéances Moodle et vos abonnements iCal (Hyperplanning…) seront réunis ici dans une prochaine version."
	/>
</Card>
