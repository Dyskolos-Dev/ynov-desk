/**
 * Convertit un fragment HTML (résumé de cours, description de devoir…) en texte brut.
 *
 * Le HTML vient de Moodle ou de l'extranet : il n'est jamais injecté dans la page.
 * `DOMParser` produit un document inerte (ni script exécuté, ni image chargée) dont on ne
 * garde que le texte.
 */
export function htmlToText(html: string | null | undefined): string {
	if (!html) return '';
	const doc = new DOMParser().parseFromString(html, 'text/html');
	// Les sauts de ligne HTML deviennent des sauts de ligne texte.
	for (const element of doc.body.querySelectorAll('br')) element.replaceWith('\n');
	for (const element of doc.body.querySelectorAll('p, div, li, h1, h2, h3, h4, h5, h6, tr')) {
		element.append('\n');
	}
	return (doc.body.textContent ?? '')
		.replace(/\u00a0/g, ' ')
		.replace(/[ \t]+\n/g, '\n')
		.replace(/\n{3,}/g, '\n\n')
		.trim();
}

/** Normalise un texte pour une recherche insensible à la casse et aux accents. */
export function normalizeSearch(text: string): string {
	return text
		.normalize('NFD')
		.replace(/[\u0300-\u036f]/g, '')
		.toLowerCase()
		.trim();
}

/** `true` si tous les mots de `query` apparaissent dans l'un des `fields`. */
export function matchesSearch(query: string, ...fields: (string | null | undefined)[]): boolean {
	const words = normalizeSearch(query).split(/\s+/).filter(Boolean);
	if (words.length === 0) return true;
	const haystack = normalizeSearch(fields.filter(Boolean).join(' '));
	return words.every((word) => haystack.includes(word));
}
