import { createHmac, timingSafeEqual } from 'node:crypto';

interface SignedResponseContext {
	key: string | undefined;
	method: string;
	path: string;
	nonce: string;
	now?: number;
}

export async function verifyBackendResponse(response: Response, context: SignedResponseContext): Promise<Buffer> {
	if (!context.key || !/^[a-f\d]{64}$/i.test(context.key)) throw new Error('API_HMAC_KEY ni pravilno nastavljen.');
	const timestamp = response.headers.get('x-besolar-timestamp');
	const signature = response.headers.get('x-besolar-signature');
	const now = context.now ?? Math.floor(Date.now() / 1000);
	if (!timestamp || !/^\d{1,12}$/.test(timestamp) || Math.abs(now - Number(timestamp)) > 30
		|| !signature || !/^[a-f\d]{64}$/i.test(signature)) throw new Error('Podpis odgovora manjka ali ni veljaven.');
	const reader = response.body?.getReader();
	const chunks: Uint8Array[] = [];
	let size = 0;
	if (reader) {
		try {
			while (true) {
				const chunk = await reader.read();
				if (chunk.done) break;
				size += chunk.value.byteLength;
				if (size > 16 * 1024 * 1024) {
					await reader.cancel();
					throw new Error('Odgovor je prevelik.');
				}
				chunks.push(chunk.value);
			}
		} finally {
			reader.releaseLock();
		}
	}
	const body = Buffer.concat(chunks, size);
	const prefix = `besolar-response-v1\n${context.method}\n${context.path}\n${response.status}\n${context.nonce}\n${timestamp}\n`;
	const expected = createHmac('sha256', Buffer.from(context.key, 'hex')).update(prefix).update(body).digest();
	if (!timingSafeEqual(expected, Buffer.from(signature, 'hex'))) throw new Error('Preverjanje podpisa ni uspelo.');
	return body;
}
