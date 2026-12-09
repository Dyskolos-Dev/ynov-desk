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
	class="group flex card-interactive flex-col overflow-hidden rounded-card border border-border bg-surface shadow-card"
>
	<div class="relative h-28 shrink-0 overflow-hidden" aria-hidden="true">
		{#if course.imageUrl && !imageFailed}
			<img
				src={course.imageUrl}
				alt=""
				loading="lazy"
				class="size-full object-cover transition-transform duration-300 ease-out group-hover:scale-[1.03]"
				onerror={() => (imageFailed = true)}
			/>
		{:else}
			<div
				class="flex size-full items-center justify-center"
				style:background="radial-gradient(120% 90% at 100% 0%, oklch(1 0 0 / 0.16),
				transparent 60%), linear-gradient(135deg, oklch(0.64 0.12 {hue}), oklch(0.5 0.14 {(hue +
					40) %
					360}))"
			>
				<span class="font-display text-3xl font-semibold tracking-tight text-white/90">
					{initials}
				</span>
			</div>
		{/if}
		{#if course.isFavourite}
			<span
				class="absolute top-2.5 right-2.5 flex size-7 items-center justify-center rounded-full bg-black/40 text-amber-300 ring-1 ring-white/15 backdrop-blur-sm"
			>
				<Star size={14} class="fill-current" />
			</span>
		{/if}
	</div>
	<div class="flex flex-1 flex-col p-4">
		{#if course.categoryName}
			<p class="truncate text-xs font-medium text-muted">{course.categoryName}</p>
		{/if}
		<h3
			class="mt-0.5 line-clamp-2 text-sm leading-snug font-semibold transition-colors group-hover:text-primary"
		>
			{course.fullName}
		</h3>
		{#if course.isFavourite}<span class="sr-only">(favori)</span>{/if}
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
