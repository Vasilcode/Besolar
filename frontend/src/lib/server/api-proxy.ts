import { randomBytes } from 'node:crypto';
import { readLimitedBody, requestDigest, signBackendRequest, verifyBackendResponse } from './integrity.ts';

const getAuth = new Set(['auth/get-session']);
const postAuth = new Set(['auth/sign-up/email', 'auth/sign-in/email', 'auth/sign-out']);

export async function proxyApi(request: Request, path: string, options: {
	backendUrl: string; key: string | undefined; clientIp: string; fetcher?: typeof fetch;
}): Promise<Response> {
	const auth = path.startsWith('auth/');
	const allowed = request.method === 'GET'
		? ['health', 'meters'].includes(path) || /^meters\/[1-9]\d*\/(?:measurements|availability|analytics|comparison|profile|duration|seasons|quality|night|patterns|insights|report|interval-export)$/.test(path) || getAuth.has(path)
		: request.method === 'POST' && (postAuth.has(path) || /^meters\/[1-9]\d*\/(?:finance|finance-report|report-export|report-prepare)$/.test(path));
	if (!allowed) return Response.json({ error: 'Neznana API pot.' }, { status: 404 });
	const url = new URL(request.url);
	if (request.method === 'POST') {
		if (request.headers.get('origin') !== url.origin) return Response.json({ error: 'Izvor zahteve ni dovoljen.' }, { status: 403 });
		if (request.headers.get('content-type')?.split(';')[0].trim().toLowerCase() !== 'application/json') {
			return Response.json({ error: 'Zahteva mora vsebovati JSON.' }, { status: 415 });
		}
	}
	const length = request.headers.get('content-length');
	if (length && /^\d+$/.test(length) && Number(length) > 64 * 1024) return Response.json({ error: 'Zahteva je prevelika.' }, { status: 413 });
	let input: Buffer = Buffer.alloc(0);
	try { input = await readLimitedBody(request, 64 * 1024); }
	catch { return Response.json({ error: 'Zahteva je prevelika.' }, { status: 413 }); }
	try {
		const target = new URL(`/api/${path}`, options.backendUrl);
		target.search = url.search;
		const nonce = randomBytes(16).toString('hex');
		const headers = new Headers({ Accept: 'application/json', 'X-Besolar-Nonce': nonce, 'User-Agent': request.headers.get('user-agent') ?? 'besolar-proxy' });
		if (auth) {
			for (const name of ['cookie', 'origin', 'user-agent']) {
				const value = request.headers.get(name);
				if (value !== null) headers.set(name, value);
			}
			if (!headers.has('origin')) headers.set('origin', url.origin);
			headers.set('x-forwarded-for', options.clientIp);
		}
		if (request.method === 'POST') headers.set('content-type', 'application/json');
		const context = { key: options.key, method: request.method, path: target.pathname + target.search, nonce, requestDigest: requestDigest(input, headers) };
		if (auth) {
			const timestamp = String(Math.floor(Date.now() / 1000));
			headers.set('x-besolar-request-time', timestamp);
			headers.set('x-besolar-request-signature', signBackendRequest(context, timestamp));
		}
		const response = await (options.fetcher ?? fetch)(target, {
			method: request.method, headers, body: request.method === 'POST' ? new Uint8Array(input) : undefined,
			signal: AbortSignal.any([request.signal, AbortSignal.timeout(path.endsWith('/report-prepare') ? 120_000 : path.endsWith('/report-export') ? 60_000 : 15_000)]), cache: 'no-store', redirect: 'error'
		});
		const body = await verifyBackendResponse(response, context);
		let contentType='application/json',filename='';
        if(response.ok&&/^meters\/[1-9]\d*\/interval-export$/.test(path)) {contentType='text/csv; charset=utf-8';filename=`elektrarna-${path.split('/')[1]}-meritve.csv`;}
        if(response.ok&&/^meters\/[1-9]\d*\/report-export$/.test(path)) {
            const format=(JSON.parse(input.toString('utf8')) as {format?:string}).format;
            if(!['csv','xlsx','pdf'].includes(format??''))throw new Error('Neveljaven izvoz.');
            if(format==='pdf'&&!body.subarray(0,5).equals(Buffer.from('%PDF-'))||format==='xlsx'&&!body.subarray(0,2).equals(Buffer.from('PK')))throw new Error('Neveljavna datoteka.');
            contentType=format==='pdf'?'application/pdf':format==='xlsx'?'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet':'text/csv; charset=utf-8';
            filename=`elektrarna-${path.split('/')[1]}-porocilo.${format}`;
        }
        const resultHeaders = new Headers({ 'Content-Type': contentType, 'Cache-Control': 'no-store', 'X-Content-Type-Options':'nosniff' });
        if(filename)resultHeaders.set('Content-Disposition',`attachment; filename="${filename}"`);
		if (auth) {
			for (const cookie of response.headers.getSetCookie()) resultHeaders.append('set-cookie', cookie);
			const retry = response.headers.get('retry-after');
			if (retry && /^\d+$/.test(retry)) resultHeaders.set('retry-after', retry);
		}
		return new Response(new Uint8Array(body), { status: response.status, headers: resultHeaders });
	} catch {
		return Response.json({ error: 'Odgovora strežnika ni bilo mogoče pridobiti ali preveriti njegove pristnosti.' }, { status: 502 });
	}
}
