import type { LayoutServerLoad } from './$types';
import { VIEW_MODE_COOKIE, readViewMode } from '#lib/preferences/view-mode.js';
import { readAuthUser } from '#lib/server/auth-session.js';

export const load: LayoutServerLoad = async (event) => {
 event.setHeaders({ 'cache-control': 'private, no-store' });
 return { ...await readAuthUser(event), viewMode: readViewMode(event.cookies.get(VIEW_MODE_COOKIE)) };
};
