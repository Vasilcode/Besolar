import { fail, redirect, type RequestEvent } from '@sveltejs/kit';
import { API_HMAC_KEY, BACKEND_URL } from '$app/env/private';
import { parseString } from 'set-cookie-parser';
import { proxyApi } from './api-proxy.js';

export interface AuthUser {
	id: string;
	name: string;
	email: string;
}

function applyCookies(event: RequestEvent, response: Response) {
	const cookies = response.headers.getSetCookie().map((raw) => {
		const cookie = parseString(raw, { decodeValues: false });
		if (!cookie) throw new Error('Neveljaven piškotek seje.');
		return cookie;
	});
	for (const cookie of cookies) {
		const sameSite = cookie.sameSite?.toLowerCase();
		event.cookies.set(cookie.name, cookie.value, {
			path: cookie.path ?? '/', domain: cookie.domain, expires: cookie.expires, maxAge: cookie.maxAge,
			httpOnly: cookie.httpOnly ?? false, secure: cookie.secure ?? false,
			sameSite: sameSite === 'strict' || sameSite === 'none' || sameSite === 'lax' ? sameSite : undefined,
			encode: (value) => value
		});
	}
}

async function callAuth(event: RequestEvent, endpoint: string, payload?: Record<string, string>) {
	if (payload !== undefined && event.request.headers.get('origin') !== event.url.origin) {
		return Response.json({ error: 'Izvor zahteve ni dovoljen.' }, { status: 403 });
	}
	const headers = new Headers({ origin: event.url.origin });
	for (const name of ['cookie', 'user-agent']) {
		const value = event.request.headers.get(name);
		if (value !== null) headers.set(name, value);
	}
	if (payload !== undefined) headers.set('content-type', 'application/json');
	const response = await proxyApi(new Request(new URL(`/api/auth/${endpoint}`, event.url), {
		method: payload === undefined ? 'GET' : 'POST', headers,
		body: payload === undefined ? undefined : JSON.stringify(payload)
	}), `auth/${endpoint}`, { backendUrl: BACKEND_URL, key: API_HMAC_KEY, clientIp: event.getClientAddress() });
	applyCookies(event, response);
	return response;
}

export async function readAuthUser(event: RequestEvent): Promise<{ user: AuthUser | null; authUnavailable: boolean }> {
	if (!event.cookies.getAll().some((cookie) => /^(?:__Secure-)?better-auth\.session_token$/.test(cookie.name) && cookie.value)) {
		return { user: null, authUnavailable: false };
	}
	try {
		const response = await callAuth(event, 'get-session');
		if (!response.ok) return { user: null, authUnavailable: true };
		const value: unknown = await response.json();
		if (value === null) return { user: null, authUnavailable: false };
		if (typeof value !== 'object' || !('user' in value) || !value.user || typeof value.user !== 'object'
			|| !('id' in value.user) || typeof value.user.id !== 'string') return { user: null, authUnavailable: true };
		return { user: { id: value.user.id,
			name: 'name' in value.user && typeof value.user.name === 'string' ? value.user.name : '',
			email: 'email' in value.user && typeof value.user.email === 'string' ? value.user.email : '' }, authUnavailable: false };
	} catch { return { user: null, authUnavailable: true }; }
}

export async function submitAuthForm(event: RequestEvent, endpoint: 'sign-in/email' | 'sign-up/email') {
	if (event.request.headers.get('origin') !== event.url.origin) return fail(403, { message: 'Izvor zahteve ni dovoljen.', email: '', name: '' });
	const contentType = event.request.headers.get('content-type')?.split(';')[0];
	if (contentType !== 'application/x-www-form-urlencoded' && contentType !== 'multipart/form-data') return fail(415, { message: 'Uporabi obrazec za prijavo.', email: '', name: '' });
	const form = await event.request.formData();
	const text = (key: string) => typeof form.get(key) === 'string' ? String(form.get(key)) : '';
	const email = text('email').trim();
	const name = text('name').trim();
	const payload: Record<string, string> = { email, password: text('password') };
	if (endpoint === 'sign-up/email') payload.name = name;
	const response = await callAuth(event, endpoint, payload);
	if (response.ok) redirect(303, '/');
	let code = '';
	try { const data = await response.json(); code = typeof data.code === 'string' ? data.code : ''; } catch { code = ''; }
	const message = response.status === 429 ? 'Preveč poskusov. Počakaj malo in poskusi znova.'
		: response.status >= 500 ? 'Prijava trenutno ni dosegljiva. Poskusi znova.'
		: response.status === 403 ? 'Zahteva ni dovoljena. Osveži stran in poskusi znova.'
		: code.includes('ALREADY_EXIST') ? 'Račun s tem e-poštnim naslovom že obstaja. Poskusi se prijaviti.'
		: code.includes('PASSWORD_TOO_SHORT') || code.includes('PASSWORD_TOO_LONG') ? 'Geslo mora imeti od 12 do 128 znakov.'
		: endpoint === 'sign-in/email' ? 'Prijava ni uspela. Preveri e-poštni naslov in geslo.'
		: 'Računa ni mogoče ustvariti. Preveri ime, e-poštni naslov in geslo.';
	return fail(response.status >= 500 ? 503 : response.status, { message, email: email.slice(0, 255), name: name.slice(0, 255) });
}

export async function signOut(event: RequestEvent) {
	const response = await callAuth(event, 'sign-out', {});
	if (!response.ok) return fail(503, { authError: 'Odjava trenutno ni uspela. Poskusi znova.' });
	redirect(303, '/prijava');
}
