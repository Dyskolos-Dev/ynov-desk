<script lang="ts">
	import Star from '@lucide/svelte/icons/star';

	import { resolve } from '$app/paths';
	import type { Course } from '#lib/api/types.js';
	import { ProgressBar } from '#lib/components/ui/index.js';

	interface Props {
		course: Course;
	}

	let { course }: Props = $props();

	let imageFailed = $state(false);

	/** Couleur stable dérivée de l'identifiant, pour les cours sans image. */
	const hue = $derived((course.id * 47) % 360);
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
	class="group flex flex-col overflow-hidden rounded-card border border-border bg-surface shadow-card transition-[box-shadow,transform] duration-150 hover:-translate-y-0.5 hover:shadow-raised"
>
	<div class="relative h-24 shrink-0 overflow-hidden" aria-hidden="true">
		{#if course.imageUrl && !imageFailed}
			<img
				src={course.imageUrl}
				alt=""
				loading="lazy"
				class="size-full object-cover"
				onerror={() => (imageFailed = true)}
			/>
		{:else}
			<div
				class="flex size-full items-center justify-center"
				style:background="linear-gradient(135deg, oklch(0.62 0.13 {hue}), oklch(0.5 0.15 {(hue +
					40) %
					360}))"
			>
				<span class="font-display text-2xl font-semibold text-white/90">{initials}</span>
			</div>
		{/if}
		{#if course.isFavourite}
			<span
				class="absolute top-2 right-2 flex size-7 items-center justify-center rounded-full bg-black/35 text-white backdrop-blur-sm"
			>
				<Star size={14} class="fill-current" />
			</span>
		{/if}
	</div>
	<div class="flex flex-1 flex-col p-4">
		{#if course.categoryName}
			<p class="truncate text-[12px] font-medium text-muted">{course.categoryName}</p>
		{/if}
		<h3 class="mt-0.5 line-clamp-2 text-sm font-semibold group-hover:text-primary">
			{course.fullName}
		</h3>
		{#if course.isFavourite}<span class="sr-only">(favori)</span>{/if}
		{#if course.progress !== null}
			<div class="mt-auto flex items-center gap-2 pt-3">
				<ProgressBar
					value={course.progress}
					label="Progression dans {course.fullName}"
					class="flex-1"
				/>
				<span class="text-[12px] text-muted tabular-nums">
					{Math.round(course.progress)} %
				</span>
			</div>
		{/if}
	</div>
</a>
