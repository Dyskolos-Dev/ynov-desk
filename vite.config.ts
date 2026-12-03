import tailwindcss from '@tailwindcss/vite';
import adapter from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

// Hôte exposé par `tauri dev` pour le développement sur appareil distant (inutile sous Windows).
const host = process.env.TAURI_DEV_HOST;
// Port du serveur de développement : doit correspondre à `build.devUrl` de `src-tauri/tauri.conf.json`.
const port = Number(process.env.YNOV_DESK_DEV_PORT ?? 1420);

export default defineConfig({
	// SvelteKit 3 : la configuration (ex-svelte.config.js) est passée au plugin.
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				// Mode runes forcé pour le projet (sauf dépendances). Pourra être retiré avec Svelte 6.
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			// Application monopage : Tauri sert `index.html` pour toutes les routes.
			adapter: adapter({ fallback: 'index.html' })
		})
	],
	// Options recommandées par Tauri.
	clearScreen: false,
	server: {
		port,
		strictPort: true,
		host: host || false,
		hmr: host ? { protocol: 'ws', host, port: port + 1 } : undefined,
		watch: {
			ignored: ['**/src-tauri/**']
		}
	},
	envPrefix: ['VITE_', 'TAURI_ENV_*']
});
