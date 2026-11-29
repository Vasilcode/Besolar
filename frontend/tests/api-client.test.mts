import assert from 'node:assert/strict';
import test from 'node:test';
import { ApiError, getHealth, getMeters } from '../src/lib/api/client.ts';

const jsonFetch = (body: unknown, status = 200): typeof fetch => async () =>
	new Response(JSON.stringify(body), { status, headers: { 'Content-Type': 'application/json' } });

test('health uses the same-origin API path and validates status', async () => {
	const fetcher: typeof fetch = async (input, init) => {
		assert.equal(input, '/api/health');
		assert.equal(init?.cache, 'no-store');
		return new Response('{"status":"ok"}');
	};
	assert.deepEqual(await getHealth(fetcher), { status: 'ok' });
	await assert.rejects(getHealth(jsonFetch({ status: 'error' })), ApiError);
});

test('meters preserves the API names and supports an empty database', async () => {
	const data = [{ id: 1, name: 'SE Demo 01' }, { id: 4, name: 'SE Demo 02' }];
	assert.deepEqual(await getMeters(jsonFetch(data)), data);
	assert.deepEqual(await getMeters(jsonFetch([])), []);
});

test('invalid meter responses cannot silently become demo data', async () => {
	for (const body of [null, {}, [{ id: '1', name: 'Mesto' }], [{ id: 1, name: '' }], [{ id: 1, name: '  ' }], [{ id: -1, name: 'Mesto' }], [{ id: 1.5, name: 'Mesto' }], [{ id: 4_294_967_296, name: 'Mesto' }]]) {
		await assert.rejects(getMeters(jsonFetch(body)), ApiError);
	}
});

test('duplicate meter ids are rejected', async () => {
	await assert.rejects(getMeters(jsonFetch([{ id: 1, name: 'A' }, { id: 1, name: 'B' }])), /podvojene/);
});

test('HTTP errors retain the status without exposing the server response body', async () => {
	await assert.rejects(getMeters(jsonFetch({ error: 'private database details' }, 500)), (error: unknown) => {
		assert.ok(error instanceof ApiError);
		assert.equal(error.status, 500);
		assert.ok(!error.message.includes('private database details'));
		return true;
	});
});

test('HTML instead of JSON produces a readable error', async () => {
	const fetcher: typeof fetch = async () => new Response('<html>Not an API</html>');
	await assert.rejects(getMeters(fetcher), /veljavnega odgovora JSON/);
});

test('an unavailable backend produces a connection error', async () => {
	const fetcher: typeof fetch = async () => { throw new TypeError('fetch failed'); };
	await assert.rejects(getHealth(fetcher), /Povezava z backendom ni na voljo/);
});
