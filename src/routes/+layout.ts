import { redirect } from '@sveltejs/kit';

import { resolve } from '$app/paths';
import { cachedSidebarPrefs } from '#lib/appearance.js';
import { HOME_ROUTE, navHref, sidebarNav } from '#lib/components/layout/nav.js';
import { cachedCustomSites } from '#lib/components/portal/sites.js';

import type { LayoutLoad } from './$types';

// Application monopage servie par Tauri : pas de rendu serveur ni de prérendu.
// adapter-static génère `build/index.html` (fallback) qui charge toutes les routes côté client.
export const ssr = false;
export const prerender = false;

/** La page de démarrage ne s'applique qu'une fois, à l'ouverture de l'application. */
let launched = false;

/**
 * Page de démarrage choisie dans Paramètres → Barre latérale (une rubrique ou un site, ajouté
 * ou non) : l'application s'ouvre sur l'accueil, et le premier chargement y redirige avant tout
 * affichage. Le réglage vient des copies locales écrites à chaque chargement des réglages (voir
 * `#lib/appearance.ts` et `cacheCustomSites`) ; une page masquée ou inconnue redevient
 * l'accueil (`sidebarNav`).
 */
export const load: LayoutLoad = ({ url }) => {
	if (launched) return;
	launched = true;
	if (url.pathname !== resolve(HOME_ROUTE)) return;
	const prefs = cachedSidebarPrefs();
	if (!prefs) return;
	const start = sidebarNav(prefs, cachedCustomSites()).startPage;
	if (start !== HOME_ROUTE) redirect(307, navHref(start));
};
