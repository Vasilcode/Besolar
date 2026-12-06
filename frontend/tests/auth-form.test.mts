import assert from 'node:assert/strict';
import test from 'node:test';
import { AuthFormError, parseAuthForm } from '../src/lib/server/auth-form.ts';

const request = (body: BodyInit, contentType?: string) => new Request('http://localhost/prijava', {
	method: 'POST', body, headers: contentType ? { 'content-type': contentType } : undefined
});

test('auth forms trim identity fields and preserve the exact password in both form encodings', async () => {
	assert.deepEqual(await parseAuthForm(request(new URLSearchParams({ email: ' test@example.si ', password: ' exact password ' })), false),
		{ email: 'test@example.si', password: ' exact password ' });
	const form = new FormData();
	form.set('email', ' test@example.si '); form.set('name', ' Živa '); form.set('password', 'varno-geslo-123');
	assert.deepEqual(await parseAuthForm(request(form), true), { email: 'test@example.si', name: 'Živa', password: 'varno-geslo-123' });
});

test('auth forms reject malformed bodies, duplicate fields, file uploads and invalid field lengths', async () => {
	const rejects = (req: Request, status: number, registration = false) => assert.rejects(parseAuthForm(req, registration),
		(error: unknown) => error instanceof AuthFormError && error.status === status);
	await rejects(request('{', 'application/json'), 415);
	await rejects(request('broken', 'multipart/form-data; boundary=broken'), 400);
	await rejects(request(new URLSearchParams('email=a%40b.si&email=c%40d.si&password=password')), 400);
	await rejects(request(new URLSearchParams({ email: '', password: 'x' })), 400);
	await rejects(request(new URLSearchParams({ email: 'a@b.si', password: 'x'.repeat(129) })), 400);
	await rejects(request(new URLSearchParams({ email: 'a@b.si', password: 'short', name: 'Janez' })), 400, true);
	const file = new FormData(); file.set('email', 'a@b.si'); file.set('password', new Blob(['secret']), 'password.txt');
	await rejects(request(file), 400);
});

test('auth forms enforce the body limit even without a content-length header', async () => {
	const body = new URLSearchParams({ email: 'a@b.si', password: 'x'.repeat(65536) });
	const req = request(body); assert.equal(req.headers.has('content-length'), false);
	await assert.rejects(parseAuthForm(req, false), (error: unknown) => error instanceof AuthFormError && error.status === 413);
});
