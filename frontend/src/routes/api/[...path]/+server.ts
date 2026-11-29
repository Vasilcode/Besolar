import type { RequestHandler } from './$types';
import process from 'node:process';

const endpoints = new Set(['health', 'meters']);

export const GET: RequestHandler = async ({ params, request }) => {
	const path = params.path ?? '';
	if (!endpoints.has(path)) {
		return Response.json({ error: 'Neznana API pot.' }, { status: 404 });
	}

	try {
		const target = new URL(`/api/${path}`, process.env.BACKEND_URL ?? 'http://127.0.0.1:3000');
		const response = await fetch(target, {
			headers: { Accept: 'application/json' },
			signal: AbortSignal.any([request.signal, AbortSignal.timeout(7_000)]),
			cache: 'no-store',
			redirect: 'error'
		});
		return new Response(response.body, {
			status: response.status,
			headers: {
				'Content-Type': response.headers.get('content-type') ?? 'application/json',
				'Cache-Control': 'no-store'
			}
		});
	} catch {
		return Response.json({ error: 'Rust backend trenutno ni dosegljiv.' }, { status: 502 });
	}
};
