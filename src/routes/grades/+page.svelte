<script lang="ts">
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import Pencil from '@lucide/svelte/icons/pencil';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { untrack, type Snippet } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import GradeTable from '#lib/components/grades/GradeTable.svelte';
	import PortalView from '#lib/components/portal/PortalView.svelte';
	import {
		Button,
		Card,
		EmptyState,
		ErrorState,
		Segmented,
		Skeleton,
		TextField
	} from '#lib/components/ui/index.js';
	import { moodleGrades } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { groupGrades } from '#lib/utils/grades.js';

	/**
	 * Notes : la page Hyperplanning de l'étudiant affichée telle quelle (site intégré). Les
	 * notes des activités Moodle restent consultables dans le second onglet.
	 */
	type View = 'hyperplanning' | 'moodle';

	const view = $derived<View>(
		page.url.searchParams.get('vue') === 'moodle' ? 'moodle' : 'hyperplanning'
	);

	function setView(value: View) {
		// Même page : seul le paramètre « vue » change.
		const href = resolve('/grades');
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- href vient de resolve()
		void goto(value === 'hyperplanning' ? href : `${href}?vue=moodle`, {
			replace: true,
			reset: false
		});
	}

	const views = [
		{ value: 'hyperplanning' as const, label: 'Hyperplanning' },
		{ value: 'moodle' as const, label: 'Moodle' }
	];

	// --- Hyperplanning ----------------------------------------------------------

	const hyperplanningUrl = $derived(settings.current?.hyperplanningUrl ?? null);

	let urlInput = $state('');
	let urlError = $state<string | null>(null);

	async function saveUrl(event: SubmitEvent) {
		event.preventDefault();
		const value = urlInput.trim();
		if (!value) {
			urlError = "Collez l'adresse de votre page Hyperplanning.";
			return;
		}
		urlError = null;
		if (await settings.update({ hyperplanningUrl: value })) urlInput = '';
		else urlError = settings.error?.message ?? "L'adresse n'a pas pu être enregistrée.";
	}

	// --- Moodle -------------------------------------------------------------------

	$effect(() => {
		const current = view;
		const moodle = session.moodleConnected;
		untrack(() => {
			if (current === 'moodle' && moodle) void moodleGrades.ensure();
		});
	});

	const moodleCourses = $derived(
		groupGrades(moodleGrades.data ?? [], (grade) => grade.courseName).sort((a, b) =>
			a.name.localeCompare(b.name, 'fr')
		)
	);
</script>

<svelte:head>
	<title>Notes · Ynov Desktop</title>
</svelte:head>

{#snippet heading()}
	<h1 class="font-display text-xl font-semibold tracking-tight">Notes</h1>
	<Segmented label="Source des notes" options={views} value={view} onchange={setView} />
{/snippet}

{#snippet toolbar(actions?: Snippet)}
	<div class="mb-3 flex min-h-9 flex-wrap items-center justify-between gap-x-4 gap-y-2">
		<div class="flex min-w-0 items-center gap-3">{@render heading()}</div>
		{#if actions}<div class="flex shrink-0 items-center gap-1">{@render actions()}</div>{/if}
	</div>
{/snippet}

{#if view === 'hyperplanning'}
	{#if hyperplanningUrl}
		<PortalView site="hyperplanning" name="Hyperplanning" header={heading}>
			{#snippet actions()}
				<a
					href={resolve('/settings')}
					class="inline-flex h-8 items-center gap-1.5 rounded-control px-3 text-caption font-medium whitespace-nowrap transition-colors hover:bg-surface-hover"
					title="Modifier l'adresse de la page Hyperplanning"
					aria-label="Modifier l'adresse de la page Hyperplanning"
				>
					<Pencil size={15} aria-hidden="true" />
					<span class="hidden lg:inline">Modifier l'adresse</span>
				</a>
			{/snippet}
		</PortalView>
	{:else}
		{@render toolbar()}
		<div class="min-h-0 flex-1 overflow-y-auto">
			{#if settings.current}
				<Card class="mx-auto max-w-2xl">
					<EmptyState
						icon={GraduationCap}
						title="Ajoutez votre page Hyperplanning"
						description="Vos notes se consultent sur Hyperplanning : collez ici l'adresse de la page où vous les voyez d'habitude (copiez-la depuis la barre d'adresse de votre navigateur). Elle s'affichera dans Ynov Desktop et votre connexion sera gardée."
					>
						{#snippet action()}
							<form class="w-full max-w-md space-y-3 text-left" onsubmit={saveUrl}>
								<TextField
									label="Adresse de la page Hyperplanning"
									type="url"
									inputmode="url"
									spellcheck={false}
									autocomplete="off"
									placeholder="https://…index-education.net/hp/etudiant"
									hint="L'adresse de la page Hyperplanning où vous consultez vos notes."
									error={urlError}
									bind:value={urlInput}
								/>
								<Button type="submit" loading={settings.saving}>
									Afficher mes notes
								</Button>
							</form>
						{/snippet}
					</EmptyState>
				</Card>
			{:else if settings.error}
				<Card class="mx-auto max-w-2xl">
					<ErrorState
						error={settings.error}
						retrying={settings.loading}
						onretry={() => void settings.load()}
					/>
				</Card>
			{:else}
				<Card class="mx-auto max-w-2xl">
					<Skeleton class="mb-4 h-5 w-1/3" />
					<Skeleton lines={3} />
				</Card>
			{/if}
		</div>
	{/if}
{:else}
	{#snippet refresh()}
		{#if session.moodleConnected}
			<Button
				variant="secondary"
				size="sm"
				loading={moodleGrades.loading}
				onclick={() => void moodleGrades.load()}
			>
				{#if !moodleGrades.loading}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
		{/if}
	{/snippet}
	{@render toolbar(refresh)}

	{#snippet skeleton()}
		<div class="space-y-4" aria-busy="true">
			{#each { length: 3 }, index (index)}
				<Card>
					<Skeleton class="mb-4 h-5 w-1/3" />
					<Skeleton lines={3} />
				</Card>
			{/each}
		</div>
	{/snippet}

	<div class="min-h-0 flex-1 overflow-y-auto">
		<ConnectGate
			service="moodle"
			description="Les notes de vos cours Moodle apparaîtront ici."
			loading={skeleton}
		>
			{#if moodleGrades.data}
				{#if moodleCourses.length === 0}
					<Card>
						<EmptyState
							icon={GraduationCap}
							title="Aucune note Moodle"
							description="Aucune activité notée dans vos cours pour le moment."
						/>
					</Card>
				{:else}
					<div class="space-y-3">
						{#each moodleCourses as course (course.name)}
							<GradeTable group={course} />
						{/each}
					</div>
				{/if}
			{:else if moodleGrades.error}
				<Card>
					<ErrorState
						error={moodleGrades.error}
						service="moodle"
						retrying={moodleGrades.loading}
						onretry={() => void moodleGrades.load()}
					/>
				</Card>
			{:else}
				{@render skeleton()}
			{/if}
		</ConnectGate>
	</div>
{/if}
