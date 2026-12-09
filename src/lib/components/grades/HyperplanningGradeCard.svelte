<script lang="ts">
	import type { HyperplanningGrade } from '#lib/api/types.js';
	import { Badge } from '#lib/components/ui/index.js';
	import { formatNumber, formatShortDate } from '#lib/utils/format.js';
	import {
		gradeTone,
		hyperplanningOn20,
		hyperplanningScale,
		parseIsoDate
	} from '#lib/utils/grades.js';

	/**
	 * Notes Hyperplanning d'une matière (en-tête : couleur, moyenne, moyenne de la classe) ou
	 * liste chronologique (`showSubject` : la matière sous chaque note).
	 */
	interface Props {
		title: string;
		grades: HyperplanningGrade[];
		/** Couleur de la matière dans Hyperplanning. */
		color?: string | null;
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
		color = null,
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

<section
	class="overflow-hidden rounded-card border border-border bg-surface shadow-card"
	aria-label={title}
>
	<header
		class="flex flex-wrap items-center justify-between gap-x-4 gap-y-1.5 border-b border-border bg-surface-muted/50 px-5 py-3"
	>
		<h3 class="flex min-w-0 items-center gap-2 text-sm font-semibold" {title}>
			{#if color}
				<span
					class="size-2.5 shrink-0 rounded-full"
					style:background-color={color}
					aria-hidden="true"
				></span>
			{/if}
			<span class="truncate">{title}</span>
		</h3>
		<div class="flex items-center gap-2">
			{#if classAverage !== null}
				<span class="text-caption text-muted tabular-nums">
					Classe {formatNumber(classAverage)}
				</span>
			{/if}
			{#if average !== null}
				<Badge variant={tone === 'neutral' ? 'neutral' : tone}>
					{estimated ? 'Moyenne estimée' : 'Moyenne'}
					{formatNumber(average)} / 20
				</Badge>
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
		<tbody class="divide-y divide-border">
			{#each grades as grade (grade.id)}
				{@const date = parseIsoDate(grade.date)}
				{@const itemTone = gradeTone(hyperplanningOn20(grade))}
				{@const scale = hyperplanningScale(grade)}
				{@const stats = classStats(grade)}
				<tr class="transition-colors hover:bg-surface-muted/40">
					<td class="px-5 py-2.5">
						<p>
							{grade.description ?? (showSubject ? 'Note' : 'Évaluation')}
							{#if grade.isBonus}<Badge variant="neutral" class="ml-1">
									Bonus
								</Badge>{/if}
							{#if grade.isOptional}
								<Badge variant="neutral" class="ml-1">Facultative</Badge>
							{/if}
						</p>
						{#if showSubject || stats}
							<p class="mt-0.5 text-caption text-muted tabular-nums">
								{[showSubject ? grade.subject : null, stats]
									.filter(Boolean)
									.join(' · ')}
							</p>
						{/if}
					</td>
					<td
						class="w-20 px-3 py-2.5 text-caption whitespace-nowrap text-muted tabular-nums"
					>
						{grade.coefficient !== null
							? `coef. ${formatNumber(grade.coefficient)}`
							: ''}
					</td>
					<td
						class="w-24 px-3 py-2.5 text-caption whitespace-nowrap text-muted tabular-nums"
					>
						{date ? formatShortDate(date) : ''}
					</td>
					<td
						class={[
							'w-32 px-5 py-2.5 text-right text-heading font-semibold whitespace-nowrap tabular-nums',
							itemTone === 'danger' && 'text-danger',
							itemTone === 'warning' && 'text-warning-soft-foreground',
							itemTone === 'success' && 'text-success-soft-foreground',
							itemTone === 'neutral' && 'text-muted'
						]}
					>
						{grade.displayValue}
						{#if scale}
							<span class="text-caption font-normal text-muted">{scale}</span>
						{/if}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</section>
