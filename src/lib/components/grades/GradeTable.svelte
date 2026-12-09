<script lang="ts">
	import { Badge } from '#lib/components/ui/index.js';
	import { formatNumber, formatShortDate, parseDate } from '#lib/utils/format.js';
	import { displayGrade, gradeOn20, gradeTone, type GradeGroup } from '#lib/utils/grades.js';

	interface Props {
		group: GradeGroup;
		/** Afficher la colonne des coefficients. */
		showCoefficient?: boolean;
	}

	let { group, showCoefficient = false }: Props = $props();

	const tone = $derived(gradeTone(group.average));
</script>

<section
	class="overflow-hidden rounded-card border border-border bg-surface shadow-card"
	aria-label={group.name}
>
	<header
		class="flex items-center justify-between gap-4 border-b border-border bg-surface-muted/50 px-5 py-3"
	>
		<h3 class="min-w-0 truncate text-sm font-semibold" title={group.name}>{group.name}</h3>
		{#if group.average !== null}
			<Badge variant={tone === 'neutral' ? 'neutral' : tone}>
				Moyenne {formatNumber(group.average)} / 20
			</Badge>
		{/if}
	</header>
	<table class="w-full text-sm">
		<thead class="sr-only">
			<tr>
				<th scope="col">Évaluation</th>
				{#if showCoefficient}<th scope="col">Coefficient</th>{/if}
				<th scope="col">Date</th>
				<th scope="col">Note</th>
			</tr>
		</thead>
		<tbody class="divide-y divide-border">
			{#each group.grades as grade, index (`${grade.id}:${index}`)}
				{@const on20 = gradeOn20(grade)}
				{@const date = parseDate(grade.gradedAt)}
				{@const itemTone = gradeTone(on20)}
				<tr class="transition-colors hover:bg-surface-muted/40">
					<td class="px-5 py-2.5">
						<p>{grade.itemName}</p>
						{#if grade.feedback}
							<p class="mt-0.5 line-clamp-2 text-caption text-muted" data-selectable>
								{grade.feedback}
							</p>
						{/if}
					</td>
					{#if showCoefficient}
						<td class="w-20 px-3 py-2.5 text-caption text-muted tabular-nums">
							{grade.coefficient !== null
								? `coef. ${formatNumber(grade.coefficient)}`
								: ''}
						</td>
					{/if}
					<td
						class="w-24 px-3 py-2.5 text-caption whitespace-nowrap text-muted tabular-nums"
					>
						{date ? formatShortDate(date) : ''}
					</td>
					<td
						class={[
							'w-28 px-5 py-2.5 text-right text-heading font-semibold whitespace-nowrap tabular-nums',
							itemTone === 'danger' && 'text-danger',
							itemTone === 'warning' && 'text-warning-soft-foreground',
							itemTone === 'success' && 'text-success-soft-foreground'
						]}
					>
						{displayGrade(grade)}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</section>
