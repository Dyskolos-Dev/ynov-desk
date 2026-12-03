// Application monopage servie par Tauri : pas de rendu serveur ni de prérendu.
// adapter-static génère `build/index.html` (fallback) qui charge toutes les routes côté client.
export const ssr = false;
export const prerender = false;
