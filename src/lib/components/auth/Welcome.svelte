<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import CircleCheck from '@lucide/svelte/icons/circle-check';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import { fade } from 'svelte/transition';

	import { resolve } from '$app/paths';
	import type { AuthService } from '#lib/api/types.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	import ServiceConnect from './ServiceConnect.svelte';

	const services: {
		service: AuthService;
		name: string;
		icon: typeof BookOpen;
		features: string[];
	}[] = [
		{
			service: 'moodle',
			name: 'Moodle',
			icon: BookOpen,
			features: [
				'Cours et fichiers synchronisés',
				'Devoirs et échéances',
				'Notifications et notes'
			]
		},
		{
			service: 'extranet',
			name: 'Extranet YNOV',
			icon: GraduationCap,
			features: ['Notes et moyennes par module', 'Absences et retards', 'Emploi du temps']
		}
	];
</script>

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
			Connectez vos comptes pour commencer.
		</p>
	</div>

	<div class="mt-10 grid gap-5 sm:grid-cols-2">
		{#each services as item (item.service)}
			{@const connected = session.isConnected(item.service)}
			<section
				class="flex flex-col rounded-card border border-border bg-surface p-6 shadow-card"
				aria-labelledby="welcome-{item.service}"
			>
				<div class="flex items-center gap-3">
					<div
						class="flex size-10 items-center justify-center rounded-xl bg-primary-soft text-primary-soft-foreground"
					>
						<item.icon size={20} aria-hidden="true" />
					</div>
					<h2 id="welcome-{item.service}" class="text-base font-semibold">{item.name}</h2>
				</div>
				<ul class="mt-4 flex-1 space-y-2 text-sm text-muted">
					{#each item.features as feature (feature)}
						<li class="flex items-center gap-2">
							<CircleCheck
								size={15}
								class="shrink-0 text-success"
								aria-hidden="true"
							/>
							{feature}
						</li>
					{/each}
				</ul>
				<div class="mt-6">
					{#if connected}
						<p
							class="flex items-center justify-center gap-2 text-sm font-medium text-success"
						>
							<CircleCheck size={16} aria-hidden="true" />
							Connecté
						</p>
					{:else}
						<ServiceConnect service={item.service} />
					{/if}
				</div>
			</section>
		{/each}
	</div>

	<div class="mt-8 space-y-2 text-center text-[13px] text-muted">
		<p class="flex items-center justify-center gap-1.5">
			<ShieldCheck size={14} aria-hidden="true" />
			La connexion se fait avec votre compte Microsoft YNOV, dans une fenêtre séparée.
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
