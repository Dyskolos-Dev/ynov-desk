<script lang="ts">
	import type { HyperplanningGrade } from '#lib/api/types.js';
	import { COLOR_CLASSES, subjectColor } from '#lib/components/courses/colors.js';
	import { Badge } from '#lib/components/ui/index.js';
	import { formatNumber, formatShortDate } from '#lib/utils/format.js';
	import {
		gradeTone,
		hyperplanningOn20,
		hyperplanningScale,
		parseIsoDate
	} from '#lib/utils/grades.js';

	import GradeChip from './GradeChip.svelte';

	/**
	 * Notes Hyperplanning d'une matière (en-tête : couleur de la DA de la matière, moyenne,
	 * moyenne de la classe) ou liste chronologique (`showSubject` : la matière sous chaque note).
	 */
	interface Props {
		title: string;
		grades: HyperplanningGrade[];
		/** Moyenne sur 20 de l'étudiant. */
		average?: number | null;
		/** Moyenne calculée par Ynov Desktop (Hyperplanning n'en donne pas). */
		estimated?: boolean;
		/** Moyenne sur 20 de la classe. */
		classAverage?: number | null;
		/** Afficher la matière de chaque note (liste chronologique). */
		showSubject?: boolean;
	}

	let {
		title,
		grades,
		average = null,
		estimated = false,
		classAverage = null,
		showSubject = false
	}: Props = $props();

	const tone = $derived(gradeTone(average));

	function classStats(grade: HyperplanningGrade): string | null {
		const parts: string[] = [];
		if (grade.classAverage !== null) parts.push(`moy. ${formatNumber(grade.classAverage)}`);
		if (grade.classMin !== null) parts.push(`min ${formatNumber(grade.classMin)}`);
		if (grade.classMax !== null) parts.push(`max ${formatNumber(grade.classMax)}`);
		return parts.length > 0 ? `Classe : ${parts.join(' · ')}` : null;
	}
</script>

<section class="overflow-hidden rounded-card bg-surface shadow-card" aria-label={title}>
	<header class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 px-5 pt-4 pb-3">
		<h3 class="flex min-w-0 items-center gap-3" {title}>
			{#if !showSubject}
				<span
					class={[
						'h-5 w-1.5 shrink-0 rounded-pill',
						COLOR_CLASSES[subjectColor(title)].bar
					]}
					aria-hidden="true"
				></span>
			{/if}
			<span class="truncate font-display text-heading font-semibold tracking-tight">
				{title}
			</span>
		</h3>
		<div class="flex items-center gap-2.5">
			{#if classAverage !== null}
				<span class="text-caption text-muted tabular-nums">
					Classe {formatNumber(classAverage)}
				</span>
			{/if}
			{#if average !== null}
				<GradeChip {tone}>
					<span class="text-xs font-medium">
						{estimated ? 'Moyenne estimée' : 'Moyenne'}
					</span>
					{formatNumber(average)}
					<span class="text-xs font-medium opacity-70">/ 20</span>
				</GradeChip>
			{/if}
		</div>
	</header>
	<table class="w-full text-sm">
		<thead class="sr-only">
			<tr>
				<th scope="col">Évaluation</th>
				<th scope="col">Coefficient</th>
				<th scope="col">Date</th>
				<th scope="col">Note</th>
			</tr>
		</thead>
		<tbody class="divide-y divide-border border-t border-border">
			{#each grades as grade (grade.id)}
				{@const date = parseIsoDate(grade.date)}
				{@const itemTone = gradeTone(hyperplanningOn20(grade))}
				{@const scale = hyperplanningScale(grade)}
				{@const stats = classStats(grade)}
				<tr class="transition-colors hover:bg-surface-muted/60">
					<td class="py-3 pr-3 pl-5">
						<p class="text-[15px] font-medium">
							{grade.description ?? (showSubject ? 'Note' : 'Évaluation')}
							{#if grade.isBonus}<Badge variant="neutral" class="ml-1">
									Bonus
								</Badge>{/if}
							{#if grade.isOptional}
								<Badge variant="neutral" class="ml-1">Facultative</Badge>
							{/if}
						</p>
						{#if showSubject || stats}
							<p
								class="mt-0.5 flex items-center gap-1.5 text-caption text-muted tabular-nums"
							>
								{#if showSubject}
									<span
										class={[
											'size-2 shrink-0 rounded-full',
											COLOR_CLASSES[subjectColor(grade.subject)].dot
										]}
										aria-hidden="true"
									></span>
								{/if}
								<span class="min-w-0">
									{[showSubject ? grade.subject : null, stats]
										.filter(Boolean)
										.join(' · ')}
								</span>
							</p>
						{/if}
					</td>
					<td
						class="hidden w-20 px-3 py-3 text-caption whitespace-nowrap text-muted tabular-nums sm:table-cell"
					>
						{grade.coefficient !== null
							? `coef. ${formatNumber(grade.coefficient)}`
							: ''}
					</td>
					<td
						class="w-24 px-3 py-3 text-caption whitespace-nowrap text-muted tabular-nums"
					>
						{date ? formatShortDate(date) : ''}
					</td>
					<td class="w-32 py-3 pr-5 pl-3 text-right">
						<GradeChip tone={itemTone}>
							{grade.displayValue}
							{#if scale}
								<span class="text-xs font-medium opacity-70">{scale}</span>
							{/if}
						</GradeChip>
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</section>
