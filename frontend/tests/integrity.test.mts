import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import test from 'node:test';
import { verifyBackendResponse } from '../src/lib/server/integrity.ts';

const context = { key: '0b'.repeat(32), method: 'GET', path: '/api/meters/1/measurements?date=2026-11-27', nonce: '0123456789abcdef0123456789abcdef', now: 1800000000 };
const body = '{"value":"0.12345678901234567890","name":"Čšž"}';
const timestamp = String(context.now);
const signature = 'b6d1b64d05e3d24cde1866caced1d519970f4f08b9cd27dd33f01c0e7d3e8789';
const response = (value = body, headers: Record<string, string> = {}, status = 200) => new Response(value, {
	status, headers: { 'x-besolar-timestamp': timestamp, 'x-besolar-signature': signature, ...headers }
});

test('verifies a shared known signature over exact UTF-8 bytes without reserializing JSON', async () => {
	assert.equal((await verifyBackendResponse(response(), context)).toString(), body);
});

test('rejects modified content, whitespace, key, status, path, nonce and HTTP method', async () => {
	await assert.rejects(verifyBackendResponse(response(body.replace('0.123', '1.123')), context));
	await assert.rejects(verifyBackendResponse(response(body + '\n'), context));
	await assert.rejects(verifyBackendResponse(response(body, {}, 400), context));
	for (const changes of [
		{ key: '0c'.repeat(32) }, { method: 'POST' },
		{ path: context.path.replace('2026-11-27', '2026-11-26') },
		{ path: context.path.replace('/1/', '/4/') }, { nonce: 'ab'.repeat(16) }
	]) await assert.rejects(verifyBackendResponse(response(), { ...context, ...changes }));
});

test('rejects old or future timestamps and unsigned or malformed responses', async () => {
	for (const now of [context.now - 31, context.now + 31]) await assert.rejects(verifyBackendResponse(response(), { ...context, now }));
	for (const headers of [
		{ 'x-besolar-signature': '' }, { 'x-besolar-signature': 'bad' },
		{ 'x-besolar-signature': 'gg'.repeat(32) }, { 'x-besolar-timestamp': '' },
		{ 'x-besolar-timestamp': 'NaN' }, { 'x-besolar-timestamp': String(context.now + 1) }
	]) await assert.rejects(verifyBackendResponse(response(body, headers), context));
	await assert.rejects(verifyBackendResponse(new Response(body), context));
});

test('fails closed when the key is absent or not a 256-bit hex key', async () => {
	for (const key of [undefined, '', 'private-password', '0b'.repeat(31), 'gg'.repeat(32)]) {
		await assert.rejects(verifyBackendResponse(response(), { ...context, key }));
	}
});

test('rejects oversized streams before accepting their signature', async () => {
	const large = new Uint8Array(16 * 1024 * 1024 + 1);
	await assert.rejects(verifyBackendResponse(new Response(large, { headers: {
		'x-besolar-timestamp': timestamp, 'x-besolar-signature': signature
	} }), context), /prevelik/);
});

test('verified backend error responses preserve their payload', async () => {
	const value = '{"error":"Merilno mesto ne obstaja."}';
	const prefix = `besolar-response-v1\nGET\n${context.path}\n404\n${context.nonce}\n${timestamp}\n`;
	const signed = createHmac('sha256', Buffer.from(context.key, 'hex')).update(prefix).update(value).digest('hex');
	assert.equal((await verifyBackendResponse(response(value, { 'x-besolar-signature': signed }, 404), context)).toString(), value);
});
