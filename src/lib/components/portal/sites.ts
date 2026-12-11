/**
 * Sites intégrés : sites préréglés (extranet, Hyperplanning, Messagerie, Teams, OneDrive) et
 * sites ajoutés par l'utilisateur (`Settings.customSites`). Miroir de
 * `PRESET_SITES`, `SITE_ICONS` et des règles de `settings::normalize` dans `src-tauri/src/`.
 *
 * Chaque site s'affiche dans `PortalView` et a sa rubrique dans la barre latérale : `/extranet`
 * et `/grades` (page Notes, avec son onglet Moodle) pour l'extranet et Hyperplanning,
 * `/site/<id>` pour les autres.
 */
import type { LucideIcon } from '@lucide/svelte';
import BookOpen from '@lucide/svelte/icons/book-open';
import Briefcase from '@lucide/svelte/icons/briefcase';
import Building from '@lucide/svelte/icons/building';
import Calendar from '@lucide/svelte/icons/calendar';
import Cloud from '@lucide/svelte/icons/cloud';
import Code from '@lucide/svelte/icons/code';
import FileText from '@lucide/svelte/icons/file-text';
import Folder from '@lucide/svelte/icons/folder';
import Globe from '@lucide/svelte/icons/globe';
import GraduationCap from '@lucide/svelte/icons/graduation-cap';
import Headset from '@lucide/svelte/icons/headset';
import Library from '@lucide/svelte/icons/library';
import Link from '@lucide/svelte/icons/link';
import Mail from '@lucide/svelte/icons/mail';
import MessageSquare from '@lucide/svelte/icons/message-square';
import Newspaper from '@lucide/svelte/icons/newspaper';
import School from '@lucide/svelte/icons/school';
import Star from '@lucide/svelte/icons/star';
import Users from '@lucide/svelte/icons/users';
import Video from '@lucide/svelte/icons/video';

import type { CustomSite, PresetSiteId, Settings, SiteIcon, SiteId } from '#lib/api/types.js';
import { subjectColor } from '#lib/components/courses/colors.js';
import type { ChipColor } from '#lib/components/ui/index.js';

/** Préfixe des rubriques des sites sans page à eux (miroir de `models::SITE_ROUTE_PREFIX`). */
export const SITE_ROUTE_PREFIX = '/site/';

/** Rubrique d'un site sans page à lui. */
export type SiteRoute = `/site/${string}`;

/** Préfixe des identifiants des sites ajoutés. */
export const CUSTOM_SITE_PREFIX = 'custom-';
/** Nombre maximal de sites ajoutés. */
export const MAX_CUSTOM_SITES = 20;
/** Longueur maximale du nom d'un site ajouté. */
export const MAX_SITE_NAME_LENGTH = 40;
/** Adresse par défaut de l'extranet (miroir de `models::DEFAULT_EXTRANET_URL`). */
export const DEFAULT_EXTRANET_URL = 'https://extranet.ynov.com';

/** Icônes proposées pour un site ajouté, dans l'ordre du sélecteur. */
export const SITE_ICONS: readonly { name: SiteIcon; label: string; icon: LucideIcon }[] = [
	{ name: 'globe', label: 'Globe', icon: Globe },
	{ name: 'link', label: 'Lien', icon: Link },
	{ name: 'star', label: 'Étoile', icon: Star },
	{ name: 'book-open', label: 'Livre', icon: BookOpen },
	{ name: 'graduation-cap', label: 'Diplôme', icon: GraduationCap },
	{ name: 'school', label: 'École', icon: School },
	{ name: 'library', label: 'Bibliothèque', icon: Library },
	{ name: 'newspaper', label: 'Actualités', icon: Newspaper },
	{ name: 'file-text', label: 'Document', icon: FileText },
	{ name: 'folder', label: 'Dossier', icon: Folder },
	{ name: 'calendar', label: 'Calendrier', icon: Calendar },
	{ name: 'mail', label: 'Courrier', icon: Mail },
	{ name: 'message-square', label: 'Messages', icon: MessageSquare },
	{ name: 'users', label: 'Équipe', icon: Users },
	{ name: 'video', label: 'Vidéo', icon: Video },
	{ name: 'briefcase', label: 'Travail', icon: Briefcase },
	{ name: 'building', label: 'Bâtiment', icon: Building },
	{ name: 'code', label: 'Code', icon: Code },
	{ name: 'cloud', label: 'Cloud', icon: Cloud },
	{ name: 'headset', label: 'Assistance', icon: Headset }
];

/** Icône d'un site ajouté sans icône connue. */
export const DEFAULT_SITE_ICON: SiteIcon = 'globe';

/** Icône Lucide d'un nom d'icône ; Globe si le nom est inconnu. */
export function siteIcon(name: string): LucideIcon {
	return SITE_ICONS.find((entry) => entry.name === name)?.icon ?? Globe;
}

export interface PresetSite {
	id: PresetSiteId;
	/** Libellé de la rubrique. */
	label: string;
	/** Nom dans une phrase : « Chargement de la messagerie… ». */
	name: string;
	icon: LucideIcon;
	/** Rubrique de la barre latérale. */
	route: '/extranet' | '/grades' | SiteRoute;
	/** Adresse par défaut ; `null` : la page du site demande de la coller (Hyperplanning). */
	defaultUrl: string | null;
	/** Où trouver l'adresse à coller (sites sans adresse par défaut). */
	urlHint?: string;
	/** Exemple d'adresse dans le champ. */
	placeholder: string;
}

/** Sites livrés avec l'application, dans l'ordre de la barre latérale. */
export const PRESET_SITES: readonly PresetSite[] = [
	{
		id: 'hyperplanning',
		label: 'Notes (Hyperplanning)',
		name: 'Hyperplanning',
		icon: GraduationCap,
		route: '/grades',
		defaultUrl: null,
		urlHint: "L'adresse de la page Hyperplanning où vous consultez vos notes.",
		placeholder: 'https://…index-education.net/hp/etudiant'
	},
	{
		id: 'extranet',
		label: 'Extranet',
		name: "l'extranet",
		icon: Globe,
		route: '/extranet',
		defaultUrl: DEFAULT_EXTRANET_URL,
		placeholder: DEFAULT_EXTRANET_URL
	},
	{
		id: 'mail',
		label: 'Messagerie',
		name: 'la messagerie',
		icon: Mail,
		route: '/site/mail',
		defaultUrl: 'https://outlook.office.com/mail/',
		placeholder: 'https://outlook.office.com/mail/'
	},
	{
		id: 'teams',
		label: 'Teams',
		name: 'Teams',
		icon: Users,
		route: '/site/teams',
		defaultUrl: 'https://teams.microsoft.com/v2/',
		placeholder: 'https://teams.microsoft.com/v2/'
	},
	{
		id: 'onedrive',
		label: 'OneDrive',
		name: 'OneDrive',
		icon: Cloud,
		route: '/site/onedrive',
		defaultUrl: 'https://www.office.com/launch/onedrive',
		placeholder: 'https://www.office.com/launch/onedrive'
	}
];

export function presetSite(id: string): PresetSite | undefined {
	return PRESET_SITES.find((preset) => preset.id === id);
}

/** Site préréglé ou ajouté, avec son adresse actuelle. */
export interface Site {
	id: SiteId;
	label: string;
	name: string;
	icon: LucideIcon;
	/** Page d'accueil d'après les réglages ; `null` tant qu'elle n'est pas renseignée. */
	url: string | null;
	route: PresetSite['route'];
	/** Site préréglé, sinon `null`. */
	preset: PresetSite | null;
	/** Site ajouté, sinon `null`. */
	custom: CustomSite | null;
}

/**
 * Couleur de la DA de la rubrique d'un site (branding/da-v2/TOKENS.md) : Hyperplanning et les
 * outils Microsoft en bleu, l'extranet en indigo ; un site ajouté prend une couleur de la palette
 * d'après son identifiant (stable même s'il est renommé).
 */
export function siteColor(id: SiteId): ChipColor {
	switch (id) {
		case 'extranet':
			return 'indigo';
		case 'hyperplanning':
		case 'mail':
		case 'teams':
		case 'onedrive':
			return 'blue';
		default:
			return subjectColor(id);
	}
}

/** Rubrique d'un site : `/extranet`, `/grades` ou `/site/<id>`. */
export function siteRoute(id: SiteId): PresetSite['route'] {
	return presetSite(id)?.route ?? `${SITE_ROUTE_PREFIX}${id}`;
}

/** Adresse d'un site préréglé d'après les réglages (sinon son adresse par défaut). */
export function presetUrl(preset: PresetSite, settings: Settings): string | null {
	switch (preset.id) {
		case 'extranet':
			return settings.extranetBaseUrl;
		case 'hyperplanning':
			return settings.hyperplanningUrl;
		default:
			return settings.siteUrls[preset.id] ?? preset.defaultUrl;
	}
}

function fromPreset(preset: PresetSite, settings: Settings): Site {
	return {
		id: preset.id,
		label: preset.label,
		name: preset.name,
		icon: preset.icon,
		url: presetUrl(preset, settings),
		route: preset.route,
		preset,
		custom: null
	};
}

function fromCustom(custom: CustomSite): Site {
	return {
		id: custom.id,
		label: custom.name,
		name: custom.name,
		icon: siteIcon(custom.icon),
		url: custom.url,
		route: siteRoute(custom.id),
		preset: null,
		custom
	};
}

/** Tous les sites : préréglés puis ajoutés. */
export function allSites(settings: Settings): Site[] {
	return [
		...PRESET_SITES.map((preset) => fromPreset(preset, settings)),
		...settings.customSites.map(fromCustom)
	];
}

/** Site d'identifiant `id`, ou `null` s'il n'existe pas (site supprimé…). */
export function findSite(id: string, settings: Settings): Site | null {
	const preset = presetSite(id);
	if (preset) return fromPreset(preset, settings);
	const custom = settings.customSites.find((site) => site.id === id);
	return custom ? fromCustom(custom) : null;
}

/**
 * Modification des réglages qui donne `url` au site préréglé ; `null` lui rend son adresse par
 * défaut (ou retire celle de Hyperplanning, dont la page redemande l'adresse).
 */
export function presetUrlPatch(
	preset: PresetSite,
	url: string | null,
	settings: Settings
): Partial<Settings> {
	switch (preset.id) {
		case 'extranet':
			return { extranetBaseUrl: url ?? DEFAULT_EXTRANET_URL };
		case 'hyperplanning':
			return { hyperplanningUrl: url };
		default: {
			const siteUrls = Object.fromEntries(
				Object.entries(settings.siteUrls).filter(([id]) => id !== preset.id)
			) as Settings['siteUrls'];
			if (url) siteUrls[preset.id] = url;
			return { siteUrls };
		}
	}
}

/** Nouvel identifiant de site ajouté : `custom-` et 10 caractères aléatoires `[a-z0-9]`. */
export function newCustomSiteId(taken: readonly string[] = []): SiteId {
	const alphabet = 'abcdefghijklmnopqrstuvwxyz0123456789';
	for (;;) {
		const bytes = crypto.getRandomValues(new Uint8Array(10));
		const suffix = Array.from(bytes, (byte) => alphabet[byte % alphabet.length]).join('');
		const id = `${CUSTOM_SITE_PREFIX}${suffix}`;
		if (!taken.includes(id)) return id;
	}
}

/**
 * Vérifie l'adresse d'un site ajouté avec les règles de `settings::normalize` (`https://`, un
 * hôte, sans identifiants) ; renvoie le message d'erreur, ou `null` si elle est valide.
 */
export function siteUrlError(raw: string): string | null {
	const value = raw.trim();
	if (!value) return "Collez l'adresse du site.";
	let url: URL;
	try {
		url = new URL(value);
	} catch {
		return "Cette adresse n'est pas valide : copiez-la depuis la barre d'adresse de votre navigateur.";
	}
	if (url.protocol !== 'https:') return "L'adresse doit commencer par https://.";
	if (!url.hostname || url.username || url.password) return "Cette adresse n'est pas valide.";
	return null;
}

/** Vérifie le nom d'un site ajouté ; renvoie le message d'erreur, ou `null`. */
export function siteNameError(raw: string): string | null {
	const length = [...raw.trim()].length;
	if (length === 0) return 'Donnez un nom au site.';
	if (length > MAX_SITE_NAME_LENGTH)
		return `Le nom ne peut pas dépasser ${MAX_SITE_NAME_LENGTH} caractères.`;
	return null;
}

// ---------------------------------------------------------------------------
// Copie locale des sites ajoutés
// ---------------------------------------------------------------------------

/**
 * Clé localStorage des sites ajoutés : avec la copie de la barre latérale (voir
 * `#lib/appearance.ts`), la barre et la page de démarrage (`src/routes/+layout.ts`) les
 * connaissent avant le chargement des réglages.
 */
const CUSTOM_SITES_STORAGE_KEY = 'ynov-desk:custom-sites';

/** Mémorise les sites ajoutés pour le prochain démarrage. */
export function cacheCustomSites(sites: readonly CustomSite[]): void {
	try {
		localStorage.setItem(CUSTOM_SITES_STORAGE_KEY, JSON.stringify(sites));
	} catch {
		// Stockage indisponible : les sites apparaîtront au chargement des réglages.
	}
}

function isCustomSite(value: unknown): value is CustomSite {
	if (typeof value !== 'object' || value === null) return false;
	const { id, name, url, icon } = value as Record<string, unknown>;
	return (
		typeof id === 'string' &&
		id.startsWith(CUSTOM_SITE_PREFIX) &&
		typeof name === 'string' &&
		typeof url === 'string' &&
		typeof icon === 'string'
	);
}

/** Sites ajoutés mémorisés au dernier lancement (vérifiés en forme seulement). */
export function cachedCustomSites(): CustomSite[] {
	try {
		const raw = localStorage.getItem(CUSTOM_SITES_STORAGE_KEY);
		if (!raw) return [];
		const parsed: unknown = JSON.parse(raw);
		return Array.isArray(parsed) ? parsed.filter(isCustomSite) : [];
	} catch {
		return [];
	}
}
