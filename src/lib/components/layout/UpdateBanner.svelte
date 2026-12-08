<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import X from '@lucide/svelte/icons/x';
	import { slide } from 'svelte/transition';

	import { Button, ProgressBar } from '#lib/components/ui/index.js';
	import { updates } from '#lib/stores/updates.svelte.js';
	import { motion } from '#lib/utils/motion.js';
</script>

{#if updates.showBanner && updates.info}
	{@const info = updates.info}
	<div
		class="border-b border-border bg-primary-soft text-primary-soft-foreground"
		role="region"
		aria-label="Mise à jour disponible"
		transition:slide={{ duration: motion(160) }}
	>
		<div class="mx-auto flex max-w-6xl items-center gap-4 px-8 py-2.5">
			<Download size={18} class="shrink-0" aria-hidden="true" />
			<div class="min-w-0 flex-1 text-sm">
				{#if updates.downloaded}
					<p class="font-medium">Installation de Ynov Desktop {info.version}…</p>
					<p class="text-[13px] opacity-80">
						L'application va redémarrer automatiquement.
					</p>
				{:else if updates.installing}
					<p class="font-medium">
						Téléchargement de Ynov Desktop {info.version}
						{updates.progressPercent === null ? '…' : `: ${updates.progressPercent} %`}
					</p>
					<ProgressBar
						value={updates.progressPercent}
						label="Téléchargement de la mise à jour"
						class="mt-1.5 max-w-sm"
					/>
				{:else}
					<p>
						<span class="font-medium">Ynov Desktop {info.version} est disponible.</span>
						L'installation prend quelques secondes puis l'application redémarre.
					</p>
				{/if}
			</div>
			{#if updates.downloaded}
				<Button size="sm" variant="secondary" onclick={() => void updates.restart()}>
					Redémarrer
				</Button>
			{:else if !updates.installing}
				<Button size="sm" onclick={() => void updates.install()}>
					Installer et redémarrer
				</Button>
				<button
					type="button"
					class="rounded-md p-1 opacity-70 transition-opacity hover:opacity-100"
					aria-label="Masquer jusqu'au prochain démarrage"
					title="Plus tard"
					onclick={() => updates.dismiss()}
				>
					<X size={16} aria-hidden="true" />
				</button>
			{/if}
		</div>
	</div>
{/if}
