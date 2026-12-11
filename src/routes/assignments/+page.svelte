<script lang="ts">
	import CircleCheckBig from '@lucide/svelte/icons/circle-check-big';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import type { Assignment } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { COLOR_CLASSES, subjectColor } from '#lib/components/courses/colors.js';
	import PageHeader from '#lib/components/layout/PageHeader.svelte';
	import {
		Badge,
		Button,
		Card,
		EmptyState,
		ErrorState,
		SearchInput,
		Segmented,
		Skeleton
	} from '#lib/components/ui/index.js';
	import {
		DUE_GROUP_LABELS,
		DUE_GROUP_ORDER,
		dueGroup,
		STATUS_LABELS,
		type DueGroup
	} from '#lib/utils/assignments.js';
	import { assignments } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { formatDue, formatRelative, parseDate } from '#lib/utils/format.js';
	import { htmlToText, matchesSearch } from '#lib/utils/html.js';
	import { openExternal } from '#lib/utils/open.js';

	type Filter = 'todo' | 'all';

	let filter = $state<Filter>('todo');
	let query = $state('');

	$effect(() => {
		if (session.moodleConnected) untrack(() => void assignments.ensure(60_000));
	});

	const now = $derived(assignments.loadedAt ? new Date(assignments.loadedAt) : new Date());

	const groups = $derived.by(() => {
		const byGroup: Partial<Record<DueGroup, Assignment[]>> = {};
		for (const assignment of assignments.data ?? []) {
			if (!matchesSearch(query, assignment.name, assignment.courseName)) continue;
			const group = dueGroup(assignment, now);
			if (
				filter === 'todo' &&
				(group === 'done' || assignment.submissionStatus === 'submitted')
			) {
				continue;
			}
			(byGroup[group] ??= []).push(assignment);
		}
		return DUE_GROUP_ORDER.filter((group) => byGroup[group]).map((group) => {
			const items = byGroup[group] ?? [];
			// Échéances passées : les plus récentes d'abord ; sinon les plus proches d'abord.
			items.sort((a, b) =>
				group === 'done'
					? (b.dueDate ?? '').localeCompare(a.dueDate ?? '')
					: (a.dueDate ?? '').localeCompare(b.dueDate ?? '')
			);
			return { group, items };
		});
	});

	const todoCount = $derived(
		(assignments.data ?? []).filter((item) => {
			const group = dueGroup(item, now);
			return group !== 'done' && item.submissionStatus !== 'submitted';
		}).length
	);

	/** Titre et pastille de chaque groupe : l'urgence se lit d'un coup d'œil. */
	const groupStyles: Record<DueGroup, { text: string; dot: string }> = {
		overdue: { text: 'text-danger', dot: 'bg-danger' },
		today: { text: 'text-warning-soft-foreground', dot: 'bg-warning' },
		week: { text: 'text-primary', dot: 'bg-accent' },
		later: { text: 'text-foreground', dot: 'bg-brand-turquoise' },
		noDate: { text: 'text-muted', dot: 'bg-border-strong' },
		done: { text: 'text-muted', dot: 'bg-border-strong' }
	};
</script>

<PageHeader title="Devoirs" description="Vos devoirs Moodle, classés par échéance.">
	{#snippet actions()}
		{#if session.moodleConnected}
			<Button
				variant="secondary"
				size="sm"
				loading={assignments.loading}
				onclick={() => void assignments.load()}
			>
				{#if !assignments.loading}<RefreshCw size={14} aria-hidden="true" />{/if}
				Actualiser
			</Button>
		{/if}
	{/snippet}
</PageHeader>

{#snippet skeleton()}
	<div class="space-y-7" aria-busy="true">
		{#each { length: 2 }, index (index)}
			<div>
				<Skeleton class="mb-3 h-4 w-32 rounded-pill" />
				<div class="space-y-2.5">
					{#each { length: 3 }, row (row)}
						<div
							class="flex items-center gap-4 rounded-card bg-surface p-4 shadow-card"
						>
							<Skeleton class="h-10 w-1.5 rounded-pill" />
							<div class="flex-1 space-y-2">
								<Skeleton class="h-4 w-1/2 rounded-pill" />
								<Skeleton class="h-3 w-1/3 rounded-pill" />
							</div>
							<Skeleton class="h-5 w-16 rounded-pill" />
						</div>
					{/each}
				</div>
			</div>
		{/each}
	</div>
{/snippet}

<ConnectGate
	service="moodle"
	description="Vos devoirs à rendre et leurs échéances apparaîtront ici."
	loading={skeleton}
>
	{#if assignments.data}
		<div class="mb-5 flex flex-wrap items-center gap-3">
			<Segmented
				label="Devoirs affichés"
				options={[
					{ value: 'todo', label: 'À rendre', count: todoCount },
					{ value: 'all', label: 'Tous', count: assignments.data.length }
				]}
				value={filter}
				onchange={(value: Filter) => (filter = value)}
			/>
			<SearchInput
				bind:value={query}
				label="Rechercher un devoir"
				placeholder="Devoir ou cours…"
				class="w-full sm:max-w-xs"
			/>
		</div>

		{#if groups.length === 0}
			<Card>
				{#if query}
					<EmptyState
						icon={ClipboardList}
						title="Aucun devoir trouvé"
						description="Aucun devoir ne correspond à « {query} »."
					/>
				{:else}
					<EmptyState
						icon={CircleCheckBig}
						title={filter === 'todo' ? 'Rien à rendre' : 'Aucun devoir'}
						description={filter === 'todo'
							? 'Vous êtes à jour : aucun devoir en attente.'
							: "Aucun devoir n'est publié dans vos cours."}
					/>
				{/if}
			</Card>
		{:else}
			<div class="space-y-7">
				{#each groups as { group, items } (group)}
					<section aria-labelledby="group-{group}">
						<h2
							id="group-{group}"
							class={[
								'mb-3 flex items-center gap-2 font-display text-[17px] font-semibold tracking-tight',
								groupStyles[group].text
							]}
						>
							<span
								class={['size-2.5 shrink-0 rounded-full', groupStyles[group].dot]}
								aria-hidden="true"
							></span>
							{DUE_GROUP_LABELS[group]}
							<Badge class="font-sans tracking-normal">
								<span class="sr-only">(</span>{items.length}<span class="sr-only">
									)
								</span>
							</Badge>
						</h2>
						<!-- Cartes de la DA : barre de 6 px à la couleur du cours (celle de sa carte). -->
						<ul class="space-y-2.5">
							{#each items as assignment (assignment.id)}
								{@const due = parseDate(assignment.dueDate)}
								{@const status = STATUS_LABELS[assignment.submissionStatus]}
								{@const description = htmlToText(assignment.description)}
								<li
									class="flex items-stretch gap-4 rounded-card bg-surface px-4.5 py-4 shadow-card"
								>
									<span
										class={[
											'w-1.5 shrink-0 rounded-pill',
											COLOR_CLASSES[subjectColor(assignment.courseName)].bar
										]}
										aria-hidden="true"
									></span>
									<div
										class="flex min-w-0 flex-1 flex-wrap items-center gap-x-4 gap-y-2"
									>
										<div class="min-w-0 flex-1 basis-64">
											<p class="text-heading font-semibold">
												{assignment.name}
											</p>
											<p class="mt-0.5 text-sm text-muted">
												{assignment.courseName ?? 'Cours inconnu'}
												{#if due}
													· <span
														class={group === 'overdue'
															? 'font-medium text-danger'
															: ''}
													>
														à rendre {formatDue(due, now)}
													</span>
													<span class="tabular-nums">
														({formatRelative(due, now)})
													</span>
												{/if}
											</p>
											{#if description}
												<p
													class="mt-1 line-clamp-1 text-caption text-muted"
												>
													{description}
												</p>
											{/if}
										</div>
										<div class="flex shrink-0 items-center gap-2">
											{#if assignment.graded}
												<Badge variant="primary">
													Noté{assignment.grade
														? ` : ${assignment.grade}`
														: ''}
												</Badge>
											{/if}
											<Badge
												variant={group === 'overdue'
													? 'danger'
													: status.variant}
												dot
											>
												{group === 'overdue' ? 'En retard' : status.label}
											</Badge>
											{#if assignment.url}
												{@const url = assignment.url}
												<Button
													variant="ghost"
													size="icon"
													class="text-muted hover:text-foreground"
													aria-label="Ouvrir « {assignment.name} » dans Moodle"
													title="Ouvrir dans Moodle"
													onclick={() => void openExternal(url)}
												>
													<ExternalLink size={15} aria-hidden="true" />
												</Button>
											{/if}
										</div>
									</div>
								</li>
							{/each}
						</ul>
					</section>
				{/each}
			</div>
		{/if}
	{:else if assignments.error}
		<Card>
			<ErrorState
				error={assignments.error}
				service="moodle"
				retrying={assignments.loading}
				onretry={() => void assignments.load()}
			/>
		</Card>
	{:else}
		{@render skeleton()}
	{/if}
</ConnectGate>
