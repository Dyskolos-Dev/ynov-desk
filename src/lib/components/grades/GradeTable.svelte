<script lang="ts">
	import { COLOR_CLASSES, subjectColor } from '#lib/components/courses/colors.js';
	import { formatNumber, formatShortDate, parseDate } from '#lib/utils/format.js';
	import { displayGrade, gradeOn20, gradeTone, type GradeGroup } from '#lib/utils/grades.js';

	import GradeChip from './GradeChip.svelte';

	/** Notes Moodle d'un cours : barre à la couleur du cours (celle de sa carte), moyenne en puce. */
	interface Props {
		group: GradeGroup;
		/** Afficher la colonne des coefficients. */
		showCoefficient?: boolean;
	}

	let { group, showCoefficient = false }: Props = $props();

	const tone = $derived(gradeTone(group.average));
</script>

<section class="overflow-hidden rounded-card bg-surface shadow-card" aria-label={group.name}>
	<header class="flex items-center justify-between gap-4 px-5 pt-4 pb-3">
		<h3 class="flex min-w-0 items-center gap-3" title={group.name}>
			<span
				class={[
					'h-5 w-1.5 shrink-0 rounded-pill',
					COLOR_CLASSES[subjectColor(group.name)].bar
				]}
				aria-hidden="true"
			></span>
			<span class="truncate font-display text-heading font-semibold tracking-tight">
				{group.name}
			</span>
		</h3>
		{#if group.average !== null}
			<GradeChip {tone}>
				<span class="text-xs font-medium">Moyenne</span>
				{formatNumber(group.average)}
				<span class="text-xs font-medium opacity-70">/ 20</span>
			</GradeChip>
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
		<tbody class="divide-y divide-border border-t border-border">
			{#each group.grades as grade, index (`${grade.id}:${index}`)}
				{@const on20 = gradeOn20(grade)}
				{@const date = parseDate(grade.gradedAt)}
				<tr class="transition-colors hover:bg-surface-muted/60">
					<td class="py-3 pr-3 pl-5">
						<p class="text-[15px] font-medium">{grade.itemName}</p>
						{#if grade.feedback}
							<p class="mt-0.5 line-clamp-2 text-caption text-muted" data-selectable>
								{grade.feedback}
							</p>
						{/if}
					</td>
					{#if showCoefficient}
						<td
							class="hidden w-20 px-3 py-3 text-caption text-muted tabular-nums sm:table-cell"
						>
							{grade.coefficient !== null
								? `coef. ${formatNumber(grade.coefficient)}`
								: ''}
						</td>
					{/if}
					<td
						class="w-24 px-3 py-3 text-caption whitespace-nowrap text-muted tabular-nums"
					>
						{date ? formatShortDate(date) : ''}
					</td>
					<td class="w-28 py-3 pr-5 pl-3 text-right">
						<GradeChip tone={gradeTone(on20)}>{displayGrade(grade)}</GradeChip>
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</section>
