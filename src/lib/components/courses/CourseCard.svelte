<script lang="ts">
	import Star from '@lucide/svelte/icons/star';

	import { resolve } from '$app/paths';
	import type { Course } from '#lib/api/types.js';
	import { ProgressBar } from '#lib/components/ui/index.js';

	import { COLOR_CLASSES, subjectColor } from './colors.js';

	/**
	 * Carte de cours de la DA : carte de 18 px, barre verticale de 6 px à la couleur du cours
	 * (la même dans Notes et Devoirs), vignette du cours ou ses initiales, titre et catégorie.
	 */
	interface Props {
		course: Course;
	}

	let { course }: Props = $props();

	let imageFailed = $state(false);

	const color = $derived(COLOR_CLASSES[subjectColor(course.fullName)]);
	const initials = $derived(
		(course.shortName || course.fullName)
			.split(/[\s_-]+/)
			.filter(Boolean)
			.slice(0, 2)
			.map((word) => word.charAt(0).toUpperCase())
			.join('')
	);
</script>

<a
	href={resolve('/courses/[id]', { id: String(course.id) })}
	class="group flex card-interactive gap-4 rounded-card bg-surface p-4 shadow-card"
>
	<span class={['w-1.5 shrink-0 self-stretch rounded-pill', color.bar]} aria-hidden="true"></span>
	<div class="flex min-w-0 flex-1 flex-col">
		<div class="flex items-start gap-3">
			<div
				class={[
					'flex size-11 shrink-0 items-center justify-center overflow-hidden rounded-control',
					color.soft
				]}
				aria-hidden="true"
			>
				{#if course.imageUrl && !imageFailed}
					<img
						src={course.imageUrl}
						alt=""
						loading="lazy"
						class="size-full object-cover"
						onerror={() => (imageFailed = true)}
					/>
				{:else}
					<span class="font-display text-[15px] font-semibold tracking-tight">
						{initials}
					</span>
				{/if}
			</div>
			<div class="min-w-0 flex-1">
				<h3
					class="line-clamp-2 text-heading leading-snug font-semibold transition-colors group-hover:text-primary"
				>
					{course.fullName}
				</h3>
				{#if course.categoryName}
					<p class="mt-0.5 truncate text-sm text-muted">{course.categoryName}</p>
				{/if}
			</div>
			{#if course.isFavourite}
				<Star
					size={16}
					class="mt-0.5 shrink-0 fill-current text-brand-orange"
					aria-hidden="true"
				/>
				<span class="sr-only">(favori)</span>
			{/if}
		</div>
		{#if course.progress !== null}
			<div class="mt-auto flex items-center gap-2.5 pt-4">
				<ProgressBar
					value={course.progress}
					label="Progression dans {course.fullName}"
					class="flex-1"
				/>
				<span class="text-xs font-medium text-muted tabular-nums">
					{Math.round(course.progress)} %
				</span>
			</div>
		{/if}
	</div>
</a>
