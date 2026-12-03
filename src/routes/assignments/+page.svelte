<script lang="ts">
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';

	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Card, EmptyState } from '#lib/components/ui/index.js';
</script>

<PageHeader title="Devoirs" description="Les devoirs de tous vos cours et leurs échéances." />

<Card>
	<EmptyState
		icon={ClipboardList}
		title="Vos devoirs arrivent bientôt"
		description="Les devoirs Moodle, leurs dates limites et leur statut de remise seront disponibles dans une prochaine version."
	/>
</Card>
