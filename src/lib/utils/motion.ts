import { prefersReducedMotion } from 'svelte/motion';

/**
 * Durée d'une transition Svelte, ramenée à 0 si Windows demande de réduire les animations.
 * (Les transitions Svelte passent par l'API Web Animations, que la règle CSS
 * `prefers-reduced-motion` de app.css n'atteint pas.)
 */
export function motion(ms: number): number {
	return prefersReducedMotion.current ? 0 : ms;
}
