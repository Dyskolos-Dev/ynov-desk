<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import MessagesSquare from '@lucide/svelte/icons/messages-square';
	import type { Attachment } from 'svelte/attachments';

	import LogoMark from '#lib/components/auth/LogoMark.svelte';
	import { IconChip, type ChipColor } from '#lib/components/ui/index.js';

	/**
	 * Première étape de l'assistant, comme le haut du site : le logo avec son halo, « Ynov
	 * Desktop » au dégradé du logo, la devise et les rubriques avec leur couleur.
	 */
	const highlights: { icon: LucideIcon; label: string; color: ChipColor }[] = [
		{ icon: BookOpen, label: 'Cours et devoirs', color: 'green' },
		{ icon: GraduationCap, label: 'Notes', color: 'rose' },
		{ icon: CalendarDays, label: 'Emploi du temps', color: 'blue' },
		{ icon: MessagesSquare, label: 'Messagerie et Teams', color: 'blue' }
	];

	const focusOnShow: Attachment<HTMLElement> = (node) => {
		node.focus({ preventScroll: true });
	};
</script>

<div class="flex flex-col items-center py-2 text-center">
	<div class="logo mb-7">
		<LogoMark halo class="size-28" />
	</div>

	<h2
		tabindex="-1"
		class="font-display text-[2.5rem] leading-[1.05] font-semibold tracking-[-0.035em] text-balance outline-none"
		{@attach focusOnShow}
	>
		Bienvenue sur <span class="text-gradient-brand">Ynov Desktop</span>
	</h2>
	<p class="mt-3 font-display text-xl font-medium tracking-[-0.01em]">
		Tout ton campus. Une seule app.
	</p>
	<p class="mt-3 max-w-md text-[15px] leading-relaxed text-pretty text-muted">
		Tout votre quotidien à YNOV dans une seule application. Quelques étapes, deux minutes à
		peine, et tout sera prêt : chaque étape facultative peut être passée et retrouvée plus tard
		dans Paramètres.
	</p>

	<ul class="mt-7 flex flex-wrap justify-center gap-2">
		{#each highlights as item, index (item.label)}
			<li
				class="pill flex h-9 items-center gap-2 rounded-pill bg-surface-muted py-1 pr-3.5 pl-1.5 text-caption font-medium"
				style:--delay="{150 + index * 70}ms"
			>
				<IconChip icon={item.icon} color={item.color} variant="solid" size="sm" />
				{item.label}
			</li>
		{/each}
	</ul>
</div>

<style>
	/* Entrée douce du logo et des rubriques ; rien si Windows demande de réduire les animations. */
	@media (prefers-reduced-motion: no-preference) {
		.logo {
			animation: pop 650ms cubic-bezier(0.34, 1.56, 0.64, 1) both;
		}

		.pill {
			animation: rise 450ms cubic-bezier(0.22, 1, 0.36, 1) var(--delay) both;
		}
	}

	@keyframes pop {
		from {
			opacity: 0;
			transform: scale(0.8);
		}
	}

	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
	}
</style>
