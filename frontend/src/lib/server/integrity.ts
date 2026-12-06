import { createHash, createHmac, timingSafeEqual } from 'node:crypto';

interface SignedResponseContext {
	key: string | undefined;
	method: string;
	path: string;
	nonce: string;
	requestDigest?: string;
	now?: number;
}

export function framedDigest(parts: (Uint8Array | null)[]): string {
	const hash = createHash('sha256');
	for (const part of parts) {
		const size = Buffer.alloc(8);
		size.writeBigUInt64BE(part === null ? 0xffffffffffffffffn : BigInt(part.byteLength));
		hash.update(size);
		if (part) hash.update(part);
	}
	return hash.digest('hex');
}

export function requestDigest(body: Uint8Array, headers: Headers): string {
	return framedDigest([body, ...['cookie', 'origin', 'user-agent', 'x-forwarded-for'].map((name) => {
		const value = headers.get(name);
		return value === null ? null : Buffer.from(value);
	})]);
}

function keyBytes(key: string | undefined): Buffer {
	if (!key || !/^[a-f\d]{64}$/i.test(key)) throw new Error('API_HMAC_KEY ni pravilno nastavljen.');
	return Buffer.from(key, 'hex');
}

export function signBackendRequest(context: SignedResponseContext, timestamp: string): string {
	return createHmac('sha256', keyBytes(context.key))
		.update(`besolar-request-v2\n${context.method}\n${context.path}\n${context.nonce}\n${timestamp}\n${context.requestDigest}\n`).digest('hex');
}

export class BodyLimitError extends Error {}

export async function readLimitedBody(response: Response | Request, maximum: number): Promise<Buffer> {
	const reader = response.body?.getReader();
	const chunks: Uint8Array[] = [];
	let size = 0;
	if (reader) {
		try {
			while (true) {
				const chunk = await reader.read();
				if (chunk.done) break;
				size += chunk.value.byteLength;
				if (size > maximum) {
					if (response instanceof Response) await reader.cancel();
					throw new BodyLimitError('Vsebina je prevelika.');
				}
				chunks.push(chunk.value);
			}
		} finally { reader.releaseLock(); }
	}
	return Buffer.concat(chunks, size);
}

export async function verifyBackendResponse(response: Response, context: SignedResponseContext): Promise<Buffer> {
	const key = keyBytes(context.key);
	const timestamp = response.headers.get('x-besolar-timestamp');
	const signature = response.headers.get('x-besolar-signature');
	const now = context.now ?? Math.floor(Date.now() / 1000);
	if (!timestamp || !/^\d{1,12}$/.test(timestamp) || Math.abs(now - Number(timestamp)) > 30
		|| !signature || !/^[a-f\d]{64}$/i.test(signature)) throw new Error('Podpis odgovora manjka ali ni veljaven.');
	const body = await readLimitedBody(response, 16 * 1024 * 1024);
	const request = context.requestDigest ?? requestDigest(Buffer.alloc(0), new Headers());
	const cookies = framedDigest(response.headers.getSetCookie().map((value) => Buffer.from(value)));
	const prefix = `besolar-response-v2\n${context.method}\n${context.path}\n${response.status}\n${context.nonce}\n${timestamp}\n${request}\n${cookies}\n`;
	const expected = createHmac('sha256', key).update(prefix).update(body).digest();
	if (!timingSafeEqual(expected, Buffer.from(signature, 'hex'))) throw new Error('Preverjanje podpisa ni uspelo.');
	return body;
}
