<script lang="ts">
	import BookOpen from '@lucide/svelte/icons/book-open';
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import GraduationCap from '@lucide/svelte/icons/graduation-cap';
	import MessagesSquare from '@lucide/svelte/icons/messages-square';
	import type { Attachment } from 'svelte/attachments';

	import logo from '#lib/assets/logo.png';

	const highlights = [
		{ icon: BookOpen, label: 'Cours et devoirs' },
		{ icon: GraduationCap, label: 'Notes' },
		{ icon: CalendarDays, label: 'Emploi du temps' },
		{ icon: MessagesSquare, label: 'Messagerie et Teams' }
	];

	const focusOnShow: Attachment<HTMLElement> = (node) => {
		node.focus({ preventScroll: true });
	};
</script>

<div class="flex flex-col items-center py-2 text-center">
	<div class="relative mb-7 size-36" aria-hidden="true">
		<div class="halo absolute inset-0 rounded-full"></div>
		<div class="orbit absolute -inset-3 rounded-full"></div>
		<img src={logo} alt="" class="logo relative size-36" draggable="false" />
	</div>

	<h2
		tabindex="-1"
		class="font-display text-[2rem] leading-tight font-semibold tracking-tight outline-none"
		{@attach focusOnShow}
	>
		Bienvenue sur <span class="gradient-text">Ynov Desktop</span>
	</h2>
	<p class="mt-3 max-w-md text-[15px] leading-relaxed text-muted">
		Tout votre quotidien à YNOV dans une seule application. Quelques étapes, deux minutes à
		peine, et tout sera prêt : chaque étape facultative peut être passée et retrouvée plus tard
		dans Paramètres.
	</p>

	<ul class="mt-6 flex flex-wrap justify-center gap-2">
		{#each highlights as item, index (item.label)}
			<li
				class="pill flex items-center gap-1.5 rounded-full border border-border bg-surface px-3 py-1.5 text-caption font-medium shadow-xs"
				style:--delay="{150 + index * 70}ms"
			>
				<item.icon size={14} class="text-primary" aria-hidden="true" />
				{item.label}
			</li>
		{/each}
	</ul>
</div>

<style>
	.halo {
		background: radial-gradient(
			circle,
			color-mix(in oklch, var(--primary) 38%, transparent) 0%,
			transparent 68%
		);
		filter: blur(18px);
		animation: breathe 4.5s ease-in-out infinite;
	}

	.orbit {
		background: conic-gradient(
			from 0deg,
			transparent 0deg,
			color-mix(in oklch, var(--primary) 55%, transparent) 90deg,
			transparent 180deg,
			color-mix(in oklch, var(--ring) 40%, transparent) 270deg,
			transparent 360deg
		);
		mask: radial-gradient(circle, transparent 64%, black 65%, black 67%, transparent 68%);
		animation: spin 12s linear infinite;
	}

	.logo {
		animation:
			pop 700ms cubic-bezier(0.34, 1.56, 0.64, 1) both,
			float 5s ease-in-out 700ms infinite;
	}

	.gradient-text {
		background: linear-gradient(
			100deg,
			var(--primary) 0%,
			color-mix(in oklch, var(--primary) 55%, var(--ring)) 55%,
			var(--primary-soft-foreground) 100%
		);
		background-clip: text;
		-webkit-background-clip: text;
		color: transparent;
	}

	.pill {
		animation: rise 450ms cubic-bezier(0.22, 1, 0.36, 1) var(--delay) both;
	}

	@keyframes pop {
		from {
			opacity: 0;
			transform: scale(0.7) rotate(-8deg);
		}
	}

	@keyframes float {
		50% {
			transform: translateY(-6px);
		}
	}

	@keyframes breathe {
		50% {
			opacity: 0.65;
			transform: scale(1.08);
		}
	}

	@keyframes spin {
		to {
			transform: rotate(360deg);
		}
	}

	@keyframes rise {
		from {
			opacity: 0;
			transform: translateY(8px);
		}
	}
</style>
