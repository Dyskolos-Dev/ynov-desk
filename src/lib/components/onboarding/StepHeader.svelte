<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import type { Attachment } from 'svelte/attachments';

	import { Badge, IconChip, type ChipColor } from '#lib/components/ui/index.js';

	/**
	 * Titre d'une étape de l'assistant. Le titre reçoit le focus à l'affichage de l'étape : un
	 * lecteur d'écran l'annonce, et Tab mène ensuite au premier champ. À la DA : pastille
	 * d'icône de la couleur de la rubrique, grand titre en Outfit.
	 */
	interface Props {
		icon: LucideIcon;
		/** Couleur de la pastille : celle de la rubrique concernée (Moodle vert…). */
		color?: ChipColor;
		title: string;
		description: string;
		/** Étape facultative : petite mention à côté de l'icône. */
		optional?: boolean;
	}

	let { icon, color = 'accent', title, description, optional = false }: Props = $props();

	const focusOnShow: Attachment<HTMLElement> = (node) => {
		node.focus({ preventScroll: true });
	};
</script>

<header class="space-y-3">
	<div class="flex items-center gap-3">
		<IconChip {icon} {color} size="lg" />
		{#if optional}
			<Badge>Facultatif</Badge>
		{/if}
	</div>
	<h2
		tabindex="-1"
		class="pt-1 font-display text-[2rem] leading-tight font-semibold tracking-[-0.03em] text-balance outline-none"
		{@attach focusOnShow}
	>
		{title}
	</h2>
	<p class="text-[15px] leading-relaxed text-muted">{description}</p>
</header>
