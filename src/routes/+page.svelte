<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';

	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import { Badge, Card, EmptyState, Skeleton } from '#lib/components/ui/index.js';
	import { session } from '#lib/stores/session.svelte.js';

	const today = new Intl.DateTimeFormat('fr-FR', {
		weekday: 'long',
		day: 'numeric',
		month: 'long'
	}).format(new Date());

	const services = $derived([
		{
			name: 'Moodle',
			description: 'Cours, fichiers, devoirs et notifications',
			connected: session.moodleConnected
		},
		{
			name: 'Extranet YNOV',
			description: 'Notes, absences et emploi du temps',
			connected: session.extranetConnected
		}
	]);
</script>

<PageHeader title="Accueil" description={today.charAt(0).toUpperCase() + today.slice(1)} />

<div class="grid gap-5 lg:grid-cols-3">
	<Card title="Prochains cours" class="lg:col-span-2">
		<EmptyState
			icon={CalendarDays}
			title="Bientôt disponible"
			description="Votre emploi du temps du jour et des prochains jours s'affichera ici."
			class="py-8"
		/>
	</Card>

	<Card title="Connexions" description="État de vos comptes">
		<ul class="space-y-4">
			{#each services as service (service.name)}
				<li class="flex items-center justify-between gap-3">
					<div class="min-w-0">
						<p class="text-sm font-medium">{service.name}</p>
						<p class="text-[13px] text-muted">{service.description}</p>
					</div>
					{#if !session.ready}
						<Skeleton class="h-5 w-20 rounded-full" />
					{:else if service.connected}
						<Badge variant="success" dot>Connecté</Badge>
					{:else}
						<Badge dot>Non connecté</Badge>
					{/if}
				</li>
			{/each}
		</ul>
		{#if session.error}
			<p class="mt-4 text-[13px] text-danger">{session.error.message}</p>
		{/if}
	</Card>

	<Card title="Devoirs à rendre">
		<EmptyState
			icon={ClipboardList}
			title="Bientôt disponible"
			description="Les devoirs Moodle à rendre prochainement apparaîtront ici."
			class="py-8"
		/>
	</Card>

	<Card title="Dernières notes" class="lg:col-span-2">
		<EmptyState
			icon={GraduationCap}
			title="Bientôt disponible"
			description="Vos dernières notes Moodle et extranet apparaîtront ici."
			class="py-8"
		/>
	</Card>
</div>
