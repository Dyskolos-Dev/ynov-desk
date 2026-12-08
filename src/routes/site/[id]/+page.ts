import { redirect } from '@sveltejs/kit';

import { resolve } from '$app/paths';

import type { PageLoad } from './$types';

/** L'extranet et Hyperplanning ont leur propre page (Notes garde son onglet Moodle). */
export const load: PageLoad = ({ params }) => {
	if (params.id === 'extranet') redirect(307, resolve('/extranet'));
	if (params.id === 'hyperplanning') redirect(307, resolve('/grades'));
};
