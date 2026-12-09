/** Résultat de la lecture d'un lien collé dans l'assistant. */
export interface CheckedLink {
	/** Lien normalisé, ou `null` si le champ est vide ou invalide. */
	url: string | null;
	/** Explication en français si le lien n'est pas valable. */
	error: string | null;
}

/**
 * Lit un lien `https://` collé depuis la barre d'adresse du navigateur. Avec `webcal`, les liens
 * `webcal://` (export iCal d'Hyperplanning) sont acceptés et deviennent des liens `https://`.
 */
export function checkHttpsLink(raw: string, { webcal = false } = {}): CheckedLink {
	let value = raw.trim();
	if (!value) return { url: null, error: null };
	if (webcal) value = value.replace(/^webcals?:\/\//i, 'https://');

	let parsed: URL;
	try {
		parsed = new URL(value);
	} catch {
		return {
			url: null,
			error: "Ce n'est pas un lien complet : copiez-le en entier depuis la barre d'adresse (il commence par https://)."
		};
	}
	if (parsed.protocol === 'http:') {
		return {
			url: null,
			error: 'Ce lien commence par http:// : il faut le lien sécurisé, qui commence par https://.'
		};
	}
	if (parsed.protocol !== 'https:' || !parsed.hostname) {
		return { url: null, error: 'Le lien doit commencer par https://.' };
	}
	return { url: parsed.href, error: null };
}
