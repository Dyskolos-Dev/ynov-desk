<script lang="ts">
	import CircleCheckBig from '@lucide/svelte/icons/circle-check-big';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import type { Assignment } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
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
		week: { text: 'text-primary', dot: 'bg-primary' },
		later: { text: 'text-foreground', dot: 'bg-border-strong' },
		noDate: { text: 'text-muted', dot: 'bg-border-strong' },
		done: { text: 'text-muted', dot: 'bg-border' }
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
				<Skeleton class="mb-3 h-3.5 w-28" />
				<Card padded={false}>
					<div class="divide-y divide-border">
						{#each { length: 3 }, row (row)}
							<div class="flex items-center gap-4 px-5 py-3.5">
								<div class="flex-1 space-y-2">
									<Skeleton class="h-4 w-1/2" />
									<Skeleton class="h-3 w-1/3" />
								</div>
								<Skeleton class="h-5 w-16 rounded-full" />
							</div>
						{/each}
					</div>
				</Card>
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
				class="w-full max-w-xs"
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
								'mb-2.5 flex items-center gap-2 text-sm font-semibold',
								groupStyles[group].text
							]}
						>
							<span
								class={['size-2 shrink-0 rounded-full', groupStyles[group].dot]}
								aria-hidden="true"
							></span>
							{DUE_GROUP_LABELS[group]}
							<span
								class="rounded-full bg-surface-muted px-1.5 text-xs font-medium text-muted tabular-nums"
							>
								<span class="sr-only">(</span>{items.length}<span class="sr-only">
									)
								</span>
							</span>
						</h2>
						<Card padded={false}>
							<ul class="divide-y divide-border">
								{#each items as assignment (assignment.id)}
									{@const due = parseDate(assignment.dueDate)}
									{@const status = STATUS_LABELS[assignment.submissionStatus]}
									{@const description = htmlToText(assignment.description)}
									<li class="flex items-start gap-4 px-5 py-3.5">
										<div class="min-w-0 flex-1">
											<p class="text-sm font-medium">{assignment.name}</p>
											<p class="mt-0.5 text-caption text-muted">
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
												<button
													type="button"
													class="rounded-md p-1.5 text-muted transition-colors hover:bg-surface-hover hover:text-foreground"
													aria-label="Ouvrir « {assignment.name} » dans Moodle"
													title="Ouvrir dans Moodle"
													onclick={() => void openExternal(url)}
												>
													<ExternalLink size={15} aria-hidden="true" />
												</button>
											{/if}
										</div>
									</li>
								{/each}
							</ul>
						</Card>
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
