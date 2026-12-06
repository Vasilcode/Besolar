import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import test from 'node:test';
import { framedDigest, requestDigest, verifyBackendResponse } from '../src/lib/server/integrity.ts';

const context = { key: '0b'.repeat(32), method: 'GET', path: '/api/meters/1/measurements?date=2026-11-27', nonce: '0123456789abcdef0123456789abcdef', now: 1800000000 };
const body = '{"value":"0.12345678901234567890","name":"Čšž"}';
const timestamp = String(context.now);
const signature = '6fa3e7943e86e6f3f5a17f60c4f96214778feb71ad0e7f83f98d3abf7c290078';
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
	const prefix = `besolar-response-v2\nGET\n${context.path}\n404\n${context.nonce}\n${timestamp}\n${requestDigest(Buffer.alloc(0), new Headers())}\n${framedDigest([])}\n`;
	const signed = createHmac('sha256', Buffer.from(context.key, 'hex')).update(prefix).update(value).digest('hex');
	assert.equal((await verifyBackendResponse(response(value, { 'x-besolar-signature': signed }, 404), context)).toString(), value);
});

test('response signature covers every Set-Cookie header and its order', async () => {
	const cookies = ['session=First; HttpOnly; Path=/', 'preference=Second; Path=/'];
	const cookieHash = framedDigest(cookies.map((cookie) => Buffer.from(cookie)));
	const prefix = `besolar-response-v2\nGET\n${context.path}\n200\n${context.nonce}\n${timestamp}\n${requestDigest(Buffer.alloc(0), new Headers())}\n${cookieHash}\n`;
	const signed = createHmac('sha256', Buffer.from(context.key, 'hex')).update(prefix).update(body).digest('hex');
	const withCookies = (values: string[]) => {
		const r = response(body, { 'x-besolar-signature': signed });
		for (const value of values) r.headers.append('set-cookie', value);
		return r;
	};
	assert.equal((await verifyBackendResponse(withCookies(cookies), context)).toString(), body);
	for (const values of [[], cookies.slice(0, 1), [...cookies].reverse(), ['session=Tampered; HttpOnly; Path=/', cookies[1]]]) {
		await assert.rejects(verifyBackendResponse(withCookies(values), context));
	}
});

test('request binding covers body, cookie, origin and trusted client address without ambiguous framing', () => {
	const headers = new Headers({ cookie: 'session=First', origin: 'http://localhost:5180', 'x-forwarded-for': '127.0.0.1' });
	const payload = Buffer.from('{"password":"example"}');
	const digest = requestDigest(payload, headers);
	assert.notEqual(digest, requestDigest(Buffer.from('{}'), headers));
	for (const name of ['cookie', 'origin', 'x-forwarded-for']) {
		const changed = new Headers(headers); changed.set(name, 'changed');
		assert.notEqual(digest, requestDigest(payload, changed));
	}
	assert.notEqual(framedDigest([Buffer.from('ab'), Buffer.from('c')]), framedDigest([Buffer.from('a'), Buffer.from('bc')]));
	assert.notEqual(framedDigest([null]), framedDigest([Buffer.alloc(0)]));
});
