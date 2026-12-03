<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';

	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Card, EmptyState } from '#lib/components/ui/index.js';
</script>

<PageHeader title="Cours" description="Vos cours Moodle, leurs contenus et leurs fichiers." />

<Card>
	<EmptyState
		icon={BookOpen}
		title="Vos cours arrivent bientôt"
		description="La liste de vos cours Moodle, avec leurs sections et la synchronisation des fichiers, sera disponible dans une prochaine version."
	/>
</Card>
