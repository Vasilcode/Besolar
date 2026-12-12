import { redirect } from '@sveltejs/kit';
import type { Actions, PageServerLoad } from './$types';
import { googleAvailable, submitAuthForm } from '#lib/server/auth-session.js';

export const load: PageServerLoad = async (event) => {
	if ((await event.parent()).user) redirect(303, '/');
	return { googleEnabled: await googleAvailable(event) };
};

export const actions = { default: (event) => submitAuthForm(event, 'sign-up/email') } satisfies Actions;
