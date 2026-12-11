<script lang="ts">
	import type { LucideIcon } from '@lucide/svelte';
	import Check from '@lucide/svelte/icons/check';
	import ClipboardList from '@lucide/svelte/icons/clipboard-list';
	import Download from '@lucide/svelte/icons/download';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import File from '@lucide/svelte/icons/file';
	import FileText from '@lucide/svelte/icons/file-text';
	import Folder from '@lucide/svelte/icons/folder';
	import FolderOpen from '@lucide/svelte/icons/folder-open';
	import Link from '@lucide/svelte/icons/link';
	import MessagesSquare from '@lucide/svelte/icons/messages-square';
	import Puzzle from '@lucide/svelte/icons/puzzle';
	import SquareCheckBig from '@lucide/svelte/icons/square-check-big';

	import { downloadFile } from '#lib/api/index.js';
	import type { CourseModule, MoodleFile } from '#lib/api/types.js';
	import { Button, IconChip, Spinner, type ChipColor } from '#lib/components/ui/index.js';
	import { toast } from '#lib/stores/toast.svelte.js';
	import { formatShortDate, formatSize, parseDate } from '#lib/utils/format.js';
	import { htmlToText } from '#lib/utils/html.js';
	import { openExternal, openLocalFile, revealLocalFile } from '#lib/utils/open.js';

	interface Props {
		courseId: number;
		module: CourseModule;
	}

	let { courseId, module }: Props = $props();

	/**
	 * Icône et couleur de la DA par type d'activité (repérage d'un coup d'œil) : contenus en bleu,
	 * devoirs en turquoise (rubrique Devoirs), tests en vert, forums en indigo.
	 */
	const kinds: Record<string, { icon: LucideIcon; color: ChipColor }> = {
		resource: { icon: FileText, color: 'blue' },
		folder: { icon: Folder, color: 'blue' },
		page: { icon: FileText, color: 'blue' },
		url: { icon: Link, color: 'gray' },
		assign: { icon: ClipboardList, color: 'turquoise' },
		quiz: { icon: SquareCheckBig, color: 'green' },
		forum: { icon: MessagesSquare, color: 'indigo' }
	};
	const kind = $derived(kinds[module.modName] ?? { icon: Puzzle, color: 'gray' as const });
	const description = $derived(htmlToText(module.description));

	/** Téléchargements en cours et chemins obtenus pendant cette visite (clé : filePath+fileName). */
	let downloading = $state<Record<string, boolean>>({});
	let downloaded = $state<Record<string, string>>({});

	const fileKey = (file: MoodleFile) => `${file.filePath}${file.fileName}`;

	async function download(file: MoodleFile) {
		const key = fileKey(file);
		downloading[key] = true;
		try {
			const path = await downloadFile(courseId, file);
			downloaded[key] = path;
			toast.success('Fichier téléchargé', {
				message: file.fileName,
				action: { label: 'Ouvrir', run: () => void openLocalFile(path) }
			});
		} catch (error) {
			toast.error(`Téléchargement de « ${file.fileName} » impossible`, error, 'moodle');
		} finally {
			delete downloading[key];
		}
	}
</script>

<li class="px-5 py-3.5">
	<div class="flex items-start gap-3">
		<IconChip icon={kind.icon} color={kind.color} class="mt-0.5" />
		<div class="min-w-0 flex-1">
			<div class="flex min-h-8 items-center gap-2">
				<p class={['text-[15px] font-medium', !module.visible && 'text-muted']}>
					{module.name}
				</p>
				{#if module.completed}
					<span
						class="flex size-5 shrink-0 items-center justify-center rounded-full bg-success-soft text-success-soft-foreground"
						title="Terminé"
					>
						<Check size={12} strokeWidth={2.5} aria-hidden="true" /><span
							class="sr-only"
						>
							Terminé
						</span>
					</span>
				{/if}
			</div>
			{#if description}
				<p class="line-clamp-2 text-sm whitespace-pre-line text-muted">
					{description}
				</p>
			{/if}

			{#if module.files.length > 0 && (module.modName === 'resource' || module.modName === 'folder')}
				<ul class="mt-2.5 space-y-1.5">
					{#each module.files as file (fileKey(file))}
						{@const key = fileKey(file)}
						{@const localPath = downloaded[key] ?? file.localPath}
						{@const modified = parseDate(file.timeModified)}
						<li
							class="flex items-center gap-3 rounded-control bg-surface-muted px-3 py-2 transition-colors hover:bg-surface-hover"
						>
							<File size={16} class="shrink-0 text-muted" aria-hidden="true" />
							<div class="min-w-0 flex-1">
								<p class="truncate text-sm font-medium" title={file.fileName}>
									{file.filePath !== '/'
										? file.filePath.replace(/^\//, '')
										: ''}{file.fileName}
								</p>
								<p class="text-xs text-muted tabular-nums">
									{formatSize(file.fileSize)}
									{#if modified}· modifié le {formatShortDate(modified)}{/if}
									{#if localPath}· <span
											class="font-medium text-success-soft-foreground"
										>
											sur cet ordinateur
										</span>{/if}
								</p>
							</div>
							{#if downloading[key]}
								<Spinner
									size="sm"
									class="mx-2 text-muted"
									label="Téléchargement de {file.fileName}"
								/>
							{:else if localPath}
								{@const path = localPath}
								<Button
									variant="secondary"
									size="sm"
									onclick={() => void openLocalFile(path)}
								>
									Ouvrir
								</Button>
								<Button
									variant="ghost"
									size="icon"
									class="text-muted hover:text-foreground"
									aria-label="Afficher {file.fileName} dans l'Explorateur"
									title="Afficher dans l'Explorateur"
									onclick={() => void revealLocalFile(path)}
								>
									<FolderOpen size={15} aria-hidden="true" />
								</Button>
							{:else}
								<Button
									variant="secondary"
									size="sm"
									aria-label="Télécharger {file.fileName}"
									onclick={() => void download(file)}
								>
									<Download size={14} aria-hidden="true" />
									<span class="hidden sm:inline">Télécharger</span>
								</Button>
							{/if}
						</li>
					{/each}
				</ul>
			{/if}
		</div>
		{#if module.url && (module.modName !== 'resource' || module.files.length === 0)}
			{@const url = module.url}
			<Button
				variant="ghost"
				size="sm"
				class="text-muted hover:text-foreground"
				aria-label="Ouvrir {module.name} dans le navigateur"
				title="Ouvrir dans le navigateur"
				onclick={() => void openExternal(url)}
			>
				<ExternalLink size={14} aria-hidden="true" />
				<span class="hidden sm:inline">Ouvrir</span>
			</Button>
		{/if}
	</div>
</li>
