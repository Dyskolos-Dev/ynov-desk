<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import X from '@lucide/svelte/icons/x';
	import { slide } from 'svelte/transition';

	import { Button, IconChip, ProgressBar } from '#lib/components/ui/index.js';
	import { updates } from '#lib/stores/updates.svelte.js';
	import { motion } from '#lib/utils/motion.js';

	interface Props {
		/** Page d'un site intégré : toute la largeur, comme son contenu (sinon la colonne des pages). */
		wide?: boolean;
	}

	let { wide = false }: Props = $props();
</script>

<!--
	Mise à jour disponible : une carte posée sur le fond de la fenêtre, au-dessus du contenu, avec
	la pastille de l'accent, des boutons en pilule et la progression au dégradé du logo.
-->
{#if updates.showBanner && updates.info}
	{@const info = updates.info}
	<div
		class={['w-full shrink-0', wide ? 'px-6 pt-5' : 'mx-auto max-w-6xl px-8 pt-6']}
		role="region"
		aria-label="Mise à jour disponible"
		transition:slide={{ duration: motion(160) }}
	>
		<div
			class="flex flex-wrap items-center gap-x-4 gap-y-3 rounded-card bg-surface py-3 pr-3 pl-4 shadow-card"
		>
			<IconChip icon={Download} color="accent" variant="solid" size="md" />
			<div class="min-w-48 flex-1 text-sm">
				{#if updates.downloaded}
					<p class="font-semibold">Installation de Ynov Desktop {info.version}…</p>
					<p class="text-caption text-muted">
						L'application va redémarrer automatiquement.
					</p>
				{:else if updates.installing}
					<p class="font-semibold">
						Téléchargement de Ynov Desktop {info.version}
						{updates.progressPercent === null ? '…' : `: ${updates.progressPercent} %`}
					</p>
					<ProgressBar
						value={updates.progressPercent}
						label="Téléchargement de la mise à jour"
						gradient
						class="mt-2 max-w-sm"
					/>
				{:else}
					<p class="font-semibold">Ynov Desktop {info.version} est disponible.</p>
					<p class="text-caption text-muted">
						L'installation prend quelques secondes puis l'application redémarre.
					</p>
				{/if}
			</div>
			{#if updates.downloaded}
				<Button size="sm" variant="secondary" onclick={() => void updates.restart()}>
					Redémarrer
				</Button>
			{:else if !updates.installing}
				<div class="flex shrink-0 items-center gap-1.5">
					<Button size="sm" onclick={() => void updates.install()}>
						Installer et redémarrer
					</Button>
					<Button
						size="icon"
						variant="ghost"
						class="text-muted hover:text-foreground"
						aria-label="Masquer jusqu'au prochain démarrage"
						title="Plus tard"
						onclick={() => updates.dismiss()}
					>
						<X size={16} aria-hidden="true" />
					</Button>
				</div>
			{/if}
		</div>
	</div>
{/if}
