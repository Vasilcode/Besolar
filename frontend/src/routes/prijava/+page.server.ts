import { redirect } from '@sveltejs/kit';
import type { Actions, PageServerLoad } from './$types';
import { googleAvailable, submitAuthForm } from '#lib/server/auth-session.js';

export const load: PageServerLoad = async (event) => {
	if ((await event.parent()).user) redirect(303, '/');
	const result = event.url.searchParams.get('google');
	const googleMessage = result === 'cancelled' ? 'Prijava z Googlom je bila preklicana.'
		: result === 'existing' ? 'Za ta e-poštni naslov že imate račun. Prijavite se z e-poštnim naslovom in geslom.'
		: result === 'failed' ? 'Prijava z Googlom ni uspela. Poskusite znova.' : undefined;
	return { googleEnabled: await googleAvailable(event), googleMessage };
};

export const actions = { default: (event) => submitAuthForm(event, 'sign-in/email') } satisfies Actions;
