/**
 * Raccourci clavier global : saisie « appuyez sur les touches » et affichage.
 *
 * Un raccourci s'écrit `Ctrl+Alt+Y` : des modificateurs (`Ctrl`, `Alt`, `Shift`, `Super`) puis une
 * touche, dans les noms compris par le backend (`src-tauri/src/shortcut.rs`), qui a le dernier mot
 * sur sa validité.
 */

/** Raccourci par défaut (miroir de `models::DEFAULT_GLOBAL_SHORTCUT`). */
export const DEFAULT_GLOBAL_SHORTCUT = 'Ctrl+Alt+Y';

/** Valeurs de `KeyboardEvent.code` des touches modificatrices. */
const MODIFIER_CODES: ReadonlySet<string> = new Set([
	'ControlLeft',
	'ControlRight',
	'AltLeft',
	'AltRight',
	'ShiftLeft',
	'ShiftRight',
	'MetaLeft',
	'MetaRight'
]);

type ModifierState = Pick<KeyboardEvent, 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>;

/** Modificateurs enfoncés, dans l'ordre d'écriture d'un raccourci. */
export function modifiersOf(event: ModifierState): string[] {
	const modifiers: string[] = [];
	if (event.ctrlKey) modifiers.push('Ctrl');
	if (event.altKey) modifiers.push('Alt');
	if (event.shiftKey) modifiers.push('Shift');
	if (event.metaKey) modifiers.push('Super');
	return modifiers;
}

/** `true` si l'événement concerne une touche modificatrice seule (Ctrl, Alt, Maj, Windows). */
export function isModifierKey(event: Pick<KeyboardEvent, 'code'>): boolean {
	return MODIFIER_CODES.has(event.code);
}

/** Nom de la touche principale : `KeyY` → `Y`, `Digit1` → `1`, sinon le code (`ArrowUp`, `F5`…). */
export function keyName(code: string): string {
	if (/^Key[A-Z]$/.test(code)) return code.slice(3);
	if (/^Digit[0-9]$/.test(code)) return code.slice(5);
	return code;
}

/**
 * Raccourci correspondant à l'événement, ou `null` s'il ne contient qu'un ou des modificateurs
 * (la saisie continue) ou aucune touche reconnaissable. Peut renvoyer un raccourci sans
 * modificateur : l'appelant décide de le refuser.
 */
export function shortcutFromEvent(
	event: ModifierState & Pick<KeyboardEvent, 'code'>
): { modifiers: string[]; shortcut: string } | null {
	if (isModifierKey(event) || !event.code || event.code === 'Unidentified') return null;
	const modifiers = modifiersOf(event);
	return { modifiers, shortcut: [...modifiers, keyName(event.code)].join('+') };
}

/** Texte affiché pour un raccourci : `Ctrl+Alt+Y` → `Ctrl + Alt + Y`. */
export function formatShortcut(shortcut: string): string {
	return shortcut
		.split('+')
		.map((part) => (part.trim().toLowerCase() === 'super' ? 'Win' : part.trim()))
		.join(' + ');
}
