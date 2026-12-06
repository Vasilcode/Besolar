import { redirect } from '@sveltejs/kit';
import type { Actions, PageServerLoad } from './$types';
import { submitAuthForm } from '#lib/server/auth-session.js';

export const load: PageServerLoad = async ({ parent }) => {
	if ((await parent()).user) redirect(303, '/');
};

export const actions = { default: (event) => submitAuthForm(event, 'sign-up/email') } satisfies Actions;
