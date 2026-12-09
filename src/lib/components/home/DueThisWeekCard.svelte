<script lang="ts">
	import CircleCheckBig from '@lucide/svelte/icons/circle-check-big';

	import { resolve } from '$app/paths';
	import type { Assignment } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { formatDue } from '#lib/utils/format.js';
	import { openExternal } from '#lib/utils/open.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import { dueThisWeek, type DueItem } from '#lib/utils/today.js';

	interface Props {
		assignments: Resource<Assignment[]>;
		now: Date;
		/** Nombre de devoirs affichés avant « + N autres ». */
		limit?: number;
	}

	let { assignments, now, limit = 5 }: Props = $props();

	const items = $derived(dueThisWeek(assignments.data ?? [], now));
	const overdueCount = $derived(items.filter((item) => item.overdue).length);
	const shown = $derived(items.slice(0, limit));
	const hidden = $derived(items.length - shown.length);

	/** Dans les 48 heures : l'échéance est mise en avant. */
	function isSoon(item: DueItem): boolean {
		return !item.overdue && item.due.getTime() - now.getTime() < 48 * 3600_000;
	}
</script>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<div class="space-y-1.5">
				<Skeleton class="h-3.5 w-3/4" />
				<Skeleton class="h-3 w-1/2" />
			</div>
		{/each}
	</div>
{/snippet}

{#snippet row(item: DueItem)}
	<span class="flex items-center gap-2">
		<span class="min-w-0 flex-1 truncate text-sm font-medium">{item.assignment.name}</span>
		{#if item.overdue}<Badge variant="danger">En retard</Badge>{/if}
	</span>
	<span class="block truncate text-[13px] text-muted">
		<span class={item.overdue || isSoon(item) ? 'font-medium text-danger' : ''}>
			{formatDue(item.due, now)}
		</span>
		{#if item.assignment.courseName}· {item.assignment.courseName}{/if}
	</span>
{/snippet}

<Card title="À rendre cette semaine">
	{#snippet actions()}
		{#if overdueCount > 0}
			<Badge variant="danger">{overdueCount} en retard</Badge>
		{/if}
		<a
			href={resolve('/assignments')}
			class="text-[13px] font-medium text-primary hover:underline"
		>
			Tout voir
		</a>
	{/snippet}
	<ConnectGate
		service="moodle"
		compact
		description="Vos devoirs à rendre apparaîtront ici."
		loading={skeleton}
	>
		{#if assignments.data}
			{#if items.length === 0}
				<EmptyState
					icon={CircleCheckBig}
					title="Rien à rendre cette semaine"
					description="Aucun devoir n'arrive à échéance dans les 7 jours."
					class="py-6"
				/>
			{:else}
				<ul class="space-y-1">
					{#each shown as item (item.assignment.id)}
						{@const url = item.assignment.url}
						<li>
							{#if url}
								<button
									type="button"
									class="block w-full rounded-control px-2 py-1.5 text-left hover:bg-surface-hover"
									onclick={() => void openExternal(url)}
								>
									{@render row(item)}
								</button>
							{:else}
								<a
									href={resolve('/assignments')}
									class="block rounded-control px-2 py-1.5 hover:bg-surface-hover"
								>
									{@render row(item)}
								</a>
							{/if}
						</li>
					{/each}
				</ul>
				{#if hidden > 0}
					<a
						href={resolve('/assignments')}
						class="mt-2 block px-2 text-[13px] font-medium text-primary hover:underline"
					>
						+ {hidden} autre{hidden > 1 ? 's' : ''}
					</a>
				{/if}
			{/if}
		{:else if assignments.error}
			<ErrorState
				error={assignments.error}
				service="moodle"
				compact
				retrying={assignments.loading}
				onretry={() => void assignments.load()}
			/>
		{:else}
			{@render skeleton()}
		{/if}
	</ConnectGate>
</Card>
