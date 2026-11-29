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

type DayFixture = ReturnType<typeof dayFixture>;

function dayFixture() {
	return {
		meter: { id: 1, name: 'SE Demo 01' }, date: '2026-11-27', timezone: 'Europe/Ljubljana',
		intervalMinutes: 15, startUtc: '2026-11-26T23:00:00Z', endUtc: '2026-11-27T23:00:00Z',
		series: [{ readingType: 'energy-import', label: 'Odjem iz omrežja', unit: 'kWh', quantity: 'energy', direction: 'import',
			measurements: [{ id: '18446744073709551615', timestamp: '2026-11-27T08:15:00Z', value: '0.12345678901234567890', hasQualityFlags: true, readingQualities: [{ readingQualityType: '3.8.0' }] }] }]
	};
}

test('daily measurements uses the selected meter and date and preserves source precision and quality', async () => {
	const { getDailyMeasurements } = await import('../src/lib/api/client.ts');
	const body = dayFixture();
	const fetcher: typeof fetch = async (input) => {
		assert.equal(input, '/api/meters/1/measurements?date=2026-11-27');
		return new Response(JSON.stringify(body));
	};
	assert.deepEqual(await getDailyMeasurements(1, body.date, fetcher), body);
});

test('empty days and unknown series remain explicit without invented units or zeros', async () => {
	const { getDailyMeasurements } = await import('../src/lib/api/client.ts');
	const body = dayFixture();
	const unknown = { ...body.series[0], unit: null, quantity: 'unknown', direction: 'unknown', measurements: [] };
	const data = await getDailyMeasurements(1, body.date, jsonFetch({ ...body, series: [unknown] }));
	assert.equal(data.series[0].unit, null);
	assert.deepEqual(data.series[0].measurements, []);
});

test('daily measurements rejects mismatched days, meters and invalid measurement values', async () => {
	const { getDailyMeasurements } = await import('../src/lib/api/client.ts');
	const corruptions: ((body: DayFixture) => void)[] = [
		(body) => { body.meter.id = 4; },
		(body) => { body.date = '2026-11-26'; },
		(body) => { body.series[0].measurements[0].value = 'NaN'; },
		(body) => { body.series[0].measurements[0].value = ''; },
		(body) => { body.series[0].measurements[0].timestamp = body.endUtc; },
		(body) => { body.series.push(body.series[0]); },
		(body) => { body.series[0].measurements.push(body.series[0].measurements[0]); }
	];
	for (const corrupt of corruptions) {
		const body = dayFixture();
		corrupt(body);
		await assert.rejects(getDailyMeasurements(1, '2026-11-27', jsonFetch(body)), ApiError);
	}
	await assert.rejects(getDailyMeasurements(1, '2026-02-30', jsonFetch(dayFixture())), ApiError);
});

test('cancelled daily requests remain cancelled', async () => {
	const { getDailyMeasurements } = await import('../src/lib/api/client.ts');
	const controller = new AbortController();
	controller.abort();
	const fetcher: typeof fetch = async (_input, init) => { init?.signal?.throwIfAborted(); return new Response('{}'); };
	await assert.rejects(getDailyMeasurements(1, '2026-11-27', fetcher, controller.signal), { name: 'AbortError' });
});

test('daily plot uses the actual 23 and 25 hour day boundaries', async () => {
	const { dailyPlot, localTime } = await import('../src/lib/charts/daily.ts');
	for (const [start, end, count] of [
		['2026-03-28T23:00:00Z', '2026-03-29T22:00:00Z', 92],
		['2026-10-24T22:00:00Z', '2026-10-25T23:00:00Z', 100]
	] as const) {
		const measurements = Array.from({ length: count }, (_, i) => ({ id: String(i), timestamp: new Date(Date.parse(start) + i * 900_000).toISOString(), value: '1', hasQualityFlags: false, readingQualities: null }));
		const plot = dailyPlot(measurements, start, end, 15);
		assert.equal(plot.segments.length, 1);
		assert.equal(plot.segments[0].length, count);
		assert.equal(plot.segments[0][0].x, 0);
		assert.equal(plot.segments[0].at(-1)!.x, (count - 1) / count);
		assert.equal(plot.ticks.at(-1), Date.parse(end));
	}
	assert.notEqual(localTime('2026-10-25T00:15:00Z', true), localTime('2026-10-25T01:15:00Z', true));
});

test('daily plot breaks at missing readings, retains real zeros and supports negative values', async () => {
	const { dailyPlot } = await import('../src/lib/charts/daily.ts');
	const measurements = ['00:00', '00:15', '00:45'].map((time, i) => ({ id: String(i), timestamp: `2026-11-27T${time}:00Z`, value: ['0', '-2', '3'][i], hasQualityFlags: false, readingQualities: null }));
	const plot = dailyPlot(measurements, '2026-11-26T23:00:00Z', '2026-11-27T23:00:00Z', 15);
	assert.deepEqual(plot.segments.map((segment) => segment.length), [2, 1]);
	assert.equal(plot.segments[0][0].row.value, '0');
	assert.ok(plot.minimum < -2 && plot.maximum > 3);
	assert.deepEqual(dailyPlot([], '2026-11-26T23:00:00Z', '2026-11-27T23:00:00Z', 15).segments, []);
});
