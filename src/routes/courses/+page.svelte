<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import SearchX from '@lucide/svelte/icons/search-x';
	import { untrack } from 'svelte';

	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import CourseCard from '#lib/components/courses/CourseCard.svelte';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import {
		Button,
		Card,
		EmptyState,
		ErrorState,
		SearchInput,
		Segmented,
		Skeleton
	} from '#lib/components/ui/index.js';
	import { courses } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { plural } from '#lib/utils/format.js';
	import { matchesSearch } from '#lib/utils/html.js';

	type Filter = 'all' | 'favourites' | 'hidden';

	let query = $state('');
	let selectedFilter = $state<Filter>('all');

	$effect(() => {
		if (session.moodleConnected) untrack(() => void courses.ensure());
	});

	const all = $derived(courses.data ?? []);
	const counts = $derived({
		all: all.filter((course) => !course.hidden).length,
		favourites: all.filter((course) => course.isFavourite && !course.hidden).length,
		hidden: all.filter((course) => course.hidden).length
	});

	/** « Masqués » disparaît quand plus aucun cours n'est masqué : retour à « Tous ». */
	const filter = $derived<Filter>(
		selectedFilter === 'hidden' && counts.hidden === 0 ? 'all' : selectedFilter
	);

	const visible = $derived(
		all
			.filter((course) =>
				filter === 'hidden'
					? course.hidden
					: !course.hidden && (filter === 'all' || course.isFavourite)
			)
			.filter((course) =>
				matchesSearch(query, course.fullName, course.shortName, course.categoryName)
			)
			// Favoris d'abord, puis les cours consultés récemment.
			.sort(
				(a, b) =>
					Number(b.isFavourite) - Number(a.isFavourite) ||
					(b.lastAccess ?? '').localeCompare(a.lastAccess ?? '') ||
					a.fullName.localeCompare(b.fullName, 'fr')
			)
	);

	const filters = $derived([
		{ value: 'all' as const, label: 'Tous', count: counts.all },
		{ value: 'favourites' as const, label: 'Favoris', count: counts.favourites },
		...(counts.hidden > 0
			? [{ value: 'hidden' as const, label: 'Masqués', count: counts.hidden }]
			: [])
	]);
</script>

<PageHeader title="Cours" description="Vos cours Moodle, leurs contenus et leurs fichiers.">
	{#snippet actions()}
		{#if session.moodleConnected}
			<Button
				variant="secondary"
				size="sm"
				loading={courses.loading}
				onclick={() => void courses.load()}
			>
				{#if !courses.loading}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#snippet skeletonGrid()}
	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3" aria-busy="true">
		{#each { length: 6 }, index (index)}
			<div class="flex gap-4 rounded-card bg-surface p-4 shadow-card">
				<Skeleton class="w-1.5 self-stretch rounded-pill" />
				<div class="flex-1">
					<div class="flex items-start gap-3">
						<Skeleton class="size-11 shrink-0 rounded-control" />
						<div class="flex-1 space-y-2 pt-0.5">
							<Skeleton class="h-4 w-4/5 rounded-pill" />
							<Skeleton class="h-3 w-1/2 rounded-pill" />
						</div>
					</div>
					<Skeleton class="mt-5 h-1.5 w-full rounded-pill" />
				</div>
			</div>
		{/each}
	</div>
{/snippet}

<ConnectGate
	service="moodle"
	description="Vos cours, leurs sections et leurs fichiers apparaîtront ici."
	loading={skeletonGrid}
>
	{#if courses.data}
		<div class="mb-5 flex flex-wrap items-center gap-3">
			<SearchInput
				bind:value={query}
				label="Rechercher un cours"
				placeholder="Rechercher un cours…"
				class="w-full sm:max-w-xs"
			/>
			<Segmented
				label="Filtrer les cours"
				options={filters}
				value={filter}
				onchange={(value: Filter) => (selectedFilter = value)}
			/>
			<p class="ml-auto text-caption text-muted tabular-nums" aria-live="polite">
				{plural(visible.length, 'cours', 'cours')}
			</p>
		</div>

		{#if visible.length > 0}
			<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
				{#each visible as course (course.id)}
					<CourseCard {course} />
				{/each}
			</div>
		{:else if query}
			<Card>
				<EmptyState
					icon={SearchX}
					title="Aucun cours trouvé"
					description="Aucun cours ne correspond à « {query} »."
				>
					{#snippet action()}
						<Button variant="secondary" size="sm" onclick={() => (query = '')}>
							Effacer la recherche
						</Button>
					{/snippet}
				</EmptyState>
			</Card>
		{:else}
			<Card>
				<EmptyState
					icon={BookOpen}
					title={filter === 'favourites' ? 'Aucun cours favori' : 'Aucun cours'}
					description={filter === 'favourites'
						? 'Marquez des cours comme favoris dans Moodle pour les retrouver ici.'
						: "Vous n'êtes inscrit à aucun cours Moodle pour le moment."}
				/>
			</Card>
		{/if}
	{:else if courses.error}
		<Card>
			<ErrorState
				error={courses.error}
				service="moodle"
				retrying={courses.loading}
				onretry={() => void courses.load()}
			/>
		</Card>
	{:else}
		{@render skeletonGrid()}
	{/if}
</ConnectGate>
