import type { Actions } from './$types';
import { signOut } from '#lib/server/auth-session.js';

export const actions = { odjava: signOut } satisfies Actions;
