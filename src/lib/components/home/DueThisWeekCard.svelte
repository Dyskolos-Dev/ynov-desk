<script lang="ts">
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import PartyPopper from '@lucide/svelte/icons/party-popper';
	import type { ClassValue } from 'svelte/elements';

	import { resolve } from '$app/paths';
	import type { Assignment } from '#lib/api/types.js';
	import ConnectGate from '#lib/components/auth/ConnectGate.svelte';
	import { Badge, Card, EmptyState, ErrorState, Skeleton } from '#lib/components/ui/index.js';
	import { formatDue } from '#lib/utils/format.js';
	import { openExternal } from '#lib/utils/open.js';
	import type { Resource } from '#lib/utils/resource.svelte.js';
	import {
		dueLabel,
		dueThisWeek,
		dueUrgency,
		type DueItem,
		type DueUrgency
	} from '#lib/utils/today.js';

	/**
	 * Devoirs à rendre dans la semaine : chaque ligne porte une barre de 6 px de la couleur de
	 * l'urgence, et la carte se termine par la fine barre au dégradé du logo, comme la maquette.
	 */
	interface Props {
		assignments: Resource<Assignment[]>;
		now: Date;
		/** Nombre de devoirs affichés avant « + N autres ». */
		limit?: number;
		class?: ClassValue;
	}

	let { assignments, now, limit = 5, class: className }: Props = $props();

	const items = $derived(dueThisWeek(assignments.data ?? [], now));
	const shown = $derived(items.slice(0, limit));
	const hidden = $derived(items.length - shown.length);

	/** Couleur de l'urgence : rouge en retard, orange aujourd'hui, bleu dans la semaine. */
	const urgencyStyles: Record<
		DueUrgency,
		{ bar: string; badge: 'danger' | 'warning' | 'info'; text: string }
	> = {
		overdue: { bar: 'bg-danger', badge: 'danger', text: 'font-medium text-danger' },
		today: { bar: 'bg-warning', badge: 'warning', text: 'font-medium text-foreground' },
		week: { bar: 'bg-info', badge: 'info', text: '' }
	};
</script>

{#snippet skeleton()}
	<div class="space-y-4" aria-busy="true">
		{#each { length: 3 }, index (index)}
			<div class="flex items-center gap-3 px-2">
				<Skeleton class="h-9 w-1.5 rounded-pill" />
				<div class="flex-1 space-y-1.5">
					<Skeleton class="h-3.5 w-3/4" />
					<Skeleton class="h-3 w-1/2" />
				</div>
			</div>
		{/each}
	</div>
{/snippet}

{#snippet row(item: DueItem)}
	{@const style = urgencyStyles[dueUrgency(item, now)]}
	<span class="flex items-center gap-3">
		<span class={['w-1.5 self-stretch rounded-pill', style.bar]} aria-hidden="true"></span>
		<span class="min-w-0 flex-1">
			<span class="block truncate text-[15px] font-semibold">{item.assignment.name}</span>
			<span class="block truncate text-[13px] text-muted">
				<span class={style.text}>{formatDue(item.due, now)}</span>
				{#if item.assignment.courseName}· {item.assignment.courseName}{/if}
			</span>
		</span>
		<Badge variant={style.badge} class="shrink-0">{dueLabel(item, now)}</Badge>
	</span>
{/snippet}

<Card title="À rendre cette semaine" icon={ClipboardList} iconColor="turquoise" class={className}>
	{#snippet actions()}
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
					icon={PartyPopper}
					tone="success"
					title="Rien à rendre cette semaine, profite !"
					description="Aucun devoir n'arrive à échéance dans les 7 prochains jours."
					class="py-6"
				/>
			{:else}
				<ul class="-mx-2 space-y-1">
					{#each shown as item (item.assignment.id)}
						{@const url = item.assignment.url}
						<li>
							{#if url}
								<button
									type="button"
									class="block w-full rounded-control px-2 py-2.5 text-left transition-colors hover:bg-surface-hover"
									onclick={() => void openExternal(url)}
								>
									{@render row(item)}
								</button>
							{:else}
								<a
									href={resolve('/assignments')}
									class="block rounded-control px-2 py-2.5 transition-colors hover:bg-surface-hover"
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
						class="mt-2 block text-[13px] font-medium text-primary hover:underline"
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
	<div class="mt-4 h-1.5 rounded-pill bg-gradient-brand" aria-hidden="true"></div>
</Card>
