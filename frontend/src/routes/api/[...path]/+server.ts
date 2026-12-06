import type { RequestHandler } from './$types';
import { API_HMAC_KEY, BACKEND_URL } from '$app/env/private';
import { proxyApi } from '#lib/server/api-proxy.js';

const handle: RequestHandler = ({ params, request, getClientAddress }) => proxyApi(request, params.path ?? '', {
	backendUrl: BACKEND_URL, key: API_HMAC_KEY, clientIp: getClientAddress()
});

export const GET = handle;
export const POST = handle;
