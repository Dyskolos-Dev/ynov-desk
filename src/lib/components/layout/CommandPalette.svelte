<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CornerDownLeft from '@lucide/svelte/icons/corner-down-left';
	import Search from '@lucide/svelte/icons/search';
	import Star from '@lucide/svelte/icons/star';
	import { tick, untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { Dialog, IconChip, Spinner, type ChipColor } from '#lib/components/ui/index.js';
	import { courses } from '#lib/stores/data.svelte.js';
	import { session } from '#lib/stores/session.svelte.js';
	import { settings } from '#lib/stores/settings.svelte.js';
	import { matchesSearch } from '#lib/utils/html.js';

	import { SETTINGS_NAV, navColor, navHref } from './nav.js';

	interface Props {
		open: boolean;
		onclose: () => void;
	}

	let { open, onclose }: Props = $props();

	interface Item {
		id: string;
		group: 'Pages' | 'Cours';
		label: string;
		detail: string | null;
		icon: LucideIcon;
		/** Couleur de la pastille : celle de la rubrique (les cours, celle de Cours). */
		color: ChipColor;
		favourite: boolean;
		href: string;
	}

	let query = $state('');
	let activeIndex = $state(0);
	let input: HTMLInputElement | undefined = $state();
	const listId = $props.id();

	$effect(() => {
		if (!open) return;
		untrack(() => {
			query = '';
			activeIndex = 0;
			if (session.moodleConnected) void courses.ensure();
		});
		void tick().then(() => input?.focus());
	});

	// Toutes les rubriques, masquées comprises (sites ajoutés aussi), puis Paramètres.
	const pageItems = $derived<Item[]>(
		[...settings.sidebar.entries, SETTINGS_NAV].map((item) => ({
			id: `page-${item.route}`,
			group: 'Pages',
			label: item.label,
			detail: null,
			icon: item.icon,
			color: item.color,
			favourite: false,
			href: navHref(item.route)
		}))
	);

	const courseItems = $derived<Item[]>(
		(courses.data ?? [])
			.filter((course) => !course.hidden)
			.map((course): Item => ({
				id: `course-${course.id}`,
				group: 'Cours',
				label: course.fullName,
				detail:
					course.shortName !== course.fullName ? course.shortName : course.categoryName,
				icon: BookOpen,
				color: navColor('/courses'),
				favourite: course.isFavourite,
				href: resolve('/courses/[id]', { id: String(course.id) })
			}))
			.sort((a, b) => Number(b.favourite) - Number(a.favourite))
	);

	const results = $derived.by(() => {
		const pages = pageItems.filter((item) => matchesSearch(query, item.label));
		const found = courseItems.filter((item) => matchesSearch(query, item.label, item.detail));
		return [...pages, ...found.slice(0, query ? 30 : 8)];
	});

	/** Sélection ramenée dans la liste quand les résultats changent (chargement des cours). */
	const selected = $derived(Math.min(activeIndex, Math.max(0, results.length - 1)));

	function select(item: Item | undefined) {
		if (!item) return;
		onclose();
		// eslint-disable-next-line svelte/no-navigation-without-resolve -- `href` vient de resolve()
		void goto(item.href);
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.key === 'ArrowDown') {
			event.preventDefault();
			activeIndex = results.length ? (selected + 1) % results.length : 0;
		} else if (event.key === 'ArrowUp') {
			event.preventDefault();
			activeIndex = results.length ? (selected - 1 + results.length) % results.length : 0;
		} else if (event.key === 'Enter') {
			event.preventDefault();
			select(results[selected]);
		}
	}

	/** Touche affichée dans le pied de la fenêtre. */
	const kbd =
		'mr-1 inline-block rounded-md bg-surface-hover px-1.5 font-sans text-label leading-5 font-medium text-foreground';

	function scrollIntoView(node: HTMLElement, active: boolean) {
		const run = (value: boolean) => {
			if (value) node.scrollIntoView({ block: 'nearest' });
		};
		run(active);
		return { update: run };
	}
</script>

<Dialog {open} {onclose} title="Recherche rapide" hideHeader class="max-w-xl">
	<div class="flex items-center gap-3 border-b border-border px-5">
		<Search size={18} strokeWidth={2.25} class="shrink-0 text-muted" aria-hidden="true" />
		<input
			bind:this={input}
			bind:value={query}
			{onkeydown}
			oninput={() => (activeIndex = 0)}
			type="text"
			role="combobox"
			aria-expanded="true"
			aria-controls={listId}
			aria-activedescendant={results[selected] ? `${listId}-${selected}` : undefined}
			aria-autocomplete="list"
			aria-label="Rechercher une page ou un cours"
			placeholder="Rechercher une page ou un cours…"
			autocomplete="off"
			spellcheck={false}
			class="h-14 min-w-0 flex-1 bg-transparent text-base outline-none placeholder:text-muted"
		/>
		{#if courses.loading}
			<Spinner size="sm" class="text-muted" label="Chargement des cours" />
		{/if}
	</div>

	<ul id={listId} role="listbox" aria-label="Résultats" class="max-h-96 overflow-y-auto p-2">
		{#each results as item, index (item.id)}
			{@const previous = results[index - 1]}
			{#if !previous || previous.group !== item.group}
				<li role="presentation" class="px-3 pt-3 pb-1.5 eyebrow text-muted">
					{item.group}
				</li>
			{/if}
			<!-- svelte-ignore a11y_click_events_have_key_events -->
			<li
				id="{listId}-{index}"
				role="option"
				aria-selected={index === selected}
				class={[
					'flex cursor-pointer items-center gap-3 rounded-control px-3 py-2 text-[15px]',
					index === selected ? 'bg-surface-hover' : ''
				]}
				onclick={() => select(item)}
				onmousemove={() => (activeIndex = index)}
				use:scrollIntoView={index === selected}
			>
				<IconChip icon={item.icon} color={item.color} variant="solid" size="sm" />
				<span class="min-w-0 flex-1 truncate">
					<span class="font-medium">{item.label}</span>
					{#if item.detail}
						<span class="ml-1 text-caption text-muted">{item.detail}</span>
					{/if}
				</span>
				{#if item.favourite}
					<Star
						size={14}
						class="shrink-0 fill-current text-warning"
						aria-label="Favori"
					/>
				{/if}
				{#if index === selected}
					<CornerDownLeft size={14} class="shrink-0 text-muted" aria-hidden="true" />
				{/if}
			</li>
		{:else}
			<li class="px-3 py-8 text-center text-sm text-muted" role="presentation">
				Aucun résultat pour « {query} ».
			</li>
		{/each}
		{#if !session.moodleConnected && session.ready}
			<li class="px-3 pt-3 pb-1 text-[13px] text-muted" role="presentation">
				Connectez-vous à Moodle pour rechercher aussi dans vos cours.
			</li>
		{:else if courses.error}
			<li class="px-3 pt-3 pb-1 text-[13px] text-muted" role="presentation">
				Cours indisponibles : {courses.error.message}
			</li>
		{/if}
	</ul>

	<footer
		class="flex flex-wrap gap-x-4 gap-y-1 border-t border-border px-5 py-2.5 text-xs text-muted"
	>
		<span><kbd class={kbd}>↑↓</kbd> naviguer</span>
		<span><kbd class={kbd}>Entrée</kbd> ouvrir</span>
		<span><kbd class={kbd}>Échap</kbd> fermer</span>
	</footer>
</Dialog>
