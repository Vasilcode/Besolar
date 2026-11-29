import type { RequestHandler } from './$types';
import { API_HMAC_KEY, BACKEND_URL } from '$app/env/private';
import { randomBytes } from 'node:crypto';
import { verifyBackendResponse } from '#lib/server/integrity.js';

const endpoints = new Set(['health', 'meters']);

export const GET: RequestHandler = async ({ params, request, url }) => {
	const path = params.path ?? '';
	if (!endpoints.has(path) && !/^meters\/[1-9]\d*\/measurements$/.test(path)) {
		return Response.json({ error: 'Neznana API pot.' }, { status: 404 });
	}

	try {
		const target = new URL(`/api/${path}`, BACKEND_URL);
		target.search = url.search;
		const nonce = randomBytes(16).toString('hex');
		const response = await fetch(target, {
			headers: { Accept: 'application/json', 'X-Besolar-Nonce': nonce },
			signal: AbortSignal.any([request.signal, AbortSignal.timeout(7_000)]),
			cache: 'no-store',
			redirect: 'error'
		});
		const body = await verifyBackendResponse(response, {
			key: API_HMAC_KEY, method: 'GET', path: target.pathname + target.search, nonce
		});
		return new Response(new Uint8Array(body), {
			status: response.status,
			headers: {
				'Content-Type': 'application/json',
				'Cache-Control': 'no-store'
			}
		});
	} catch {
		return Response.json({ error: 'Odgovora Rust backenda ni mogoče varno preveriti ali pridobiti.' }, { status: 502 });
	}
};
