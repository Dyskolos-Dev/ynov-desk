<script lang="ts">
	import Command from '@lucide/svelte/icons/command';
	import Keyboard from '@lucide/svelte/icons/keyboard';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';

	import type { Settings } from '#lib/api/types.js';
	import { Badge, Button, Card, Switch } from '#lib/components/ui/index.js';
	import { settings } from '#lib/stores/settings.svelte.js';

	import SettingRow from './SettingRow.svelte';

	import {
		DEFAULT_GLOBAL_SHORTCUT,
		formatShortcut,
		isModifierKey,
		modifiersOf,
		shortcutFromEvent
	} from './shortcut.js';

	/**
	 * Paramètres → Raccourci clavier : combinaison globale qui affiche Ynov Desktop (même réduit dans
	 * la zone de notification) ou le masque s'il est déjà au premier plan. Le changement est
	 * enregistré et appliqué aussitôt ; si Windows refuse la combinaison (déjà prise par une autre
	 * application), elle est gardée mais signalée « non enregistrée ».
	 */
	interface Props {
		current: Settings;
	}

	let { current }: Props = $props();

	const id = $props.id();

	const shortcut = $derived(current.globalShortcut);
	const enabled = $derived(shortcut !== null);
	const isDefault = $derived(shortcut === DEFAULT_GLOBAL_SHORTCUT);

	// Dernière combinaison choisie : réactiver le raccourci la retrouve.
	let remembered = $state(DEFAULT_GLOBAL_SHORTCUT);
	$effect(() => {
		if (shortcut !== null) remembered = shortcut;
	});

	// --- Saisie « appuyez sur les touches » -----------------------------------------------

	let capturing = $state(false);
	/** Modificateurs actuellement enfoncés pendant la saisie. */
	let pressed = $state<string[]>([]);
	let hint = $state<string | null>(null);

	function startCapture() {
		hint = null;
		pressed = [];
		capturing = true;
	}

	function stopCapture() {
		capturing = false;
		pressed = [];
	}

	async function onkeydown(event: KeyboardEvent) {
		if (!capturing) return;
		// Tab seul : le focus passe à l'élément suivant (la perte de focus annule la saisie).
		if (event.key === 'Tab' && !modifiersOf(event).length) return;
		// Ni Windows ni les raccourcis de l'application (Ctrl+K…) ne doivent réagir.
		event.preventDefault();
		event.stopPropagation();
		if (event.key === 'Escape' && !modifiersOf(event).length) {
			hint = null;
			stopCapture();
			return;
		}
		pressed = modifiersOf(event);
		if (isModifierKey(event)) return;
		const result = shortcutFromEvent(event);
		if (!result) return;
		if (!result.modifiers.length) {
			hint = 'Ajoutez au moins une touche Ctrl, Alt, Maj ou Windows.';
			return;
		}
		hint = null;
		stopCapture();
		if (result.shortcut !== shortcut)
			await settings.update({ globalShortcut: result.shortcut });
	}

	function onkeyup(event: KeyboardEvent) {
		if (capturing) pressed = modifiersOf(event);
	}

	function toggle(checked: boolean) {
		hint = null;
		stopCapture();
		void settings.update({ globalShortcut: checked ? remembered : null });
	}

	function reset() {
		hint = null;
		stopCapture();
		void settings.update({ globalShortcut: DEFAULT_GLOBAL_SHORTCUT });
	}

	const status = $derived(settings.shortcut);
</script>

<Card
	title="Raccourci clavier"
	description="Depuis n'importe quelle application, affiche Ynov Desktop (même réduit dans la zone de notification) ou le masque s'il est déjà au premier plan."
>
	<ul class="divide-y divide-border">
		<SettingRow icon={Command} color="orange">
			<Switch
				label="Activer le raccourci clavier global"
				description="Désactivé, Ynov Desktop ne réserve aucune combinaison de touches."
				checked={enabled}
				disabled={settings.saving}
				onchange={toggle}
			/>
		</SettingRow>

		{#if shortcut !== null}
			<SettingRow
				icon={Keyboard}
				color="gray"
				label="Combinaison"
				description="Cliquez sur la combinaison puis appuyez sur les touches (au moins Ctrl, Alt, Maj ou Windows, plus une touche). Échap annule."
				labelId="{id}-label"
				descriptionId="{id}-help"
			>
				<button
					type="button"
					aria-labelledby="{id}-label"
					aria-describedby="{id}-help"
					disabled={settings.saving}
					onclick={startCapture}
					{onkeydown}
					{onkeyup}
					onblur={() => {
						if (capturing) stopCapture();
					}}
					class={[
						'inline-flex h-9 min-w-44 items-center justify-center gap-2 rounded-pill border bg-surface-muted px-4 text-sm shadow-xs transition-colors outline-none focus-visible:outline-2 focus-visible:outline-offset-0 focus-visible:outline-ring disabled:opacity-50',
						capturing ? 'border-primary text-muted' : 'border-border-strong font-medium'
					]}
				>
					{#if capturing}
						{pressed.length
							? `${formatShortcut(pressed.join('+'))} + …`
							: 'Appuyez sur les touches…'}
					{:else}
						{formatShortcut(shortcut)}
					{/if}
				</button>
				<Button
					variant="secondary"
					size="sm"
					disabled={isDefault || settings.saving}
					onclick={reset}
				>
					<RotateCcw size={14} aria-hidden="true" />
					Réinitialiser
				</Button>
			</SettingRow>
		{/if}
	</ul>

	{#if shortcut !== null}
		<div class="mt-3 min-h-6 text-caption" role="status" aria-live="polite">
			{#if hint}
				<p class="text-danger">{hint}</p>
			{:else if status?.error}
				<p class="text-danger" role="alert">
					<Badge variant="danger" dot>Non enregistré</Badge>
					{status.error}
				</p>
			{:else if status?.registered}
				<Badge variant="success" dot>Actif</Badge>
			{/if}
		</div>
	{/if}
</Card>
