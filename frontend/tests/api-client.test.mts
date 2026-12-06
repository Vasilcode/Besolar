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
		energyBalance: null, intervalMinutes: 15, timestampMeaning: 'intervalEnd', startUtc: '2026-11-26T23:00:00Z', endUtc: '2026-11-27T23:00:00Z',
		series: [{ readingType: 'energy-import', label: 'Odjem iz omrežja', unit: 'kWh', quantity: 'energy', direction: 'import',
			analysis: null, summary: { count: 1, qualityFlagCount: 1, maximum: '0.12345678901234567890' },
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
	const unknown = { ...body.series[0], unit: null, quantity: 'unknown', direction: 'unknown', measurements: [], summary: { count: 0, qualityFlagCount: 0, maximum: null } };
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
		(body) => { body.series[0].measurements[0].timestamp = body.startUtc; },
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
		const measurements = Array.from({ length: count }, (_, i) => ({ id: String(i), timestamp: new Date(Date.parse(start) + (i + 1) * 900_000).toISOString(), value: '1', hasQualityFlags: false, readingQualities: null }));
		const plot = dailyPlot(measurements, start, end, 15);
		assert.equal(new Set(plot.data.map((point) => point.group)).size, 1);
		assert.equal(plot.data.length, count);
		assert.equal(plot.data[0].time, Date.parse(start));
		assert.equal((plot.data.at(-1)!.time - plot.start) / (plot.end - plot.start), (count - 1) / count);
		assert.equal(plot.ticks.at(-1), Date.parse(end));
	}
	assert.notEqual(localTime('2026-10-25T00:15:00Z', true), localTime('2026-10-25T01:15:00Z', true));
});

test('daily plot breaks at missing readings, retains real zeros and supports negative values', async () => {
	const { dailyPlot } = await import('../src/lib/charts/daily.ts');
	const measurements = ['00:00', '00:15', '00:45'].map((time, i) => ({ id: String(i), timestamp: `2026-11-27T${time}:00Z`, value: ['0', '-2', '3'][i], hasQualityFlags: false, readingQualities: null }));
	const plot = dailyPlot(measurements, '2026-11-26T23:00:00Z', '2026-11-27T23:00:00Z', 15);
	assert.deepEqual([0, 1].map((group) => plot.data.filter((point) => point.group === group).length), [2, 1]);
	assert.equal(plot.data[0].row.value, '0');
	assert.ok(plot.minimum < -2 && plot.maximum > 3);
	assert.deepEqual(dailyPlot([], '2026-11-26T23:00:00Z', '2026-11-27T23:00:00Z', 15).data, []);
});

test('decimal labels keep every digit without a floating-point conversion', async () => {
	const { decimalLabel } = await import('../src/lib/charts/daily.ts');
	assert.equal(decimalLabel('9007199254740992.00000000000000000002'), '9.007.199.254.740.992,00000000000000000002');
	assert.equal(decimalLabel('-1234.5'), '-1.234,5');
});


test('end-stamped source readings preserve final midnight and repeated or off-grid records for diagnostics', async () => {
	const { getDailyMeasurements } = await import('../src/lib/api/client.ts');
	const end = dayFixture();
	end.series[0].measurements[0].timestamp = end.endUtc;
	assert.equal((await getDailyMeasurements(1, end.date, jsonFetch(end))).series[0].measurements[0].timestamp, end.endUtc);
	for (const timestamp of [end.startUtc, '2026-11-27T23:15:00Z']) {
		const invalid = dayFixture(); invalid.series[0].measurements[0].timestamp = timestamp;
		await assert.rejects(getDailyMeasurements(1, invalid.date, jsonFetch(invalid)), ApiError);
	}
	await assert.rejects(getDailyMeasurements(1, end.date, jsonFetch({ ...end, timestampMeaning: 'intervalStart' })), ApiError);
	const repeated = dayFixture();
	repeated.series[0].measurements.push({ ...repeated.series[0].measurements[0], id: '2' });
	repeated.series[0].summary.count = 2;
	repeated.series[0].summary.qualityFlagCount = 2;
	assert.equal((await getDailyMeasurements(1, repeated.date, jsonFetch(repeated))).series[0].measurements.length, 2);
	const offGrid = dayFixture();
	offGrid.series[0].measurements[0].timestamp = '2026-11-27T08:16:00Z';
	assert.equal((await getDailyMeasurements(1, offGrid.date, jsonFetch(offGrid))).series[0].measurements[0].timestamp, '2026-11-27T08:16:00Z');
});

test('interval labels retain both UTC offsets across the repeated autumn hour', async () => {
	const { intervalLabel } = await import('../src/lib/charts/daily.ts');
	const label = intervalLabel('2026-10-25T01:00:00Z', 15);
	assert.match(label, /02:45 GMT.*2/);
	assert.match(label, /02:00 GMT.*1/);
});


test('metric display rounds half even without losing large integer digits', async () => {
	const { metricLabel } = await import('../src/lib/charts/daily.ts');
	assert.equal(metricLabel('9007199254740992.1235'), '9.007.199.254.740.992,124');
	assert.equal(metricLabel('1.2345'), '1,234');
	assert.equal(metricLabel('-1.2355'), '-1,236');
	assert.equal(metricLabel('-0.0004'), '0');
	assert.equal(metricLabel(null), '—');
});

function calculatedDay() {
	const body=dayFixture();
	return {...body, series: body.series.map(series=>({...series, analysis: {
		valueBasis: 'availableIntervals', qualityStatus: 'annotationsUnclassified', divisionDecimalPlaces: 12,
		coverage: {expectedIntervals:96,receivedIntervals:1,usableIntervals:1,missingIntervals:95,duplicateIntervals:0,invalidReadings:0,annotatedIntervals:1,unannotatedIntervals:0,coveredSeconds:900,receivedPercent:'1.041666666667',usablePercent:'1.041666666667',status:'partial'},
		available: {intervalCount:1,energyKwh:series.measurements[0].value,averagePowerKw:'0.493827156049',maximumPowerKw:'0.493827156049',peakIntervalEndUtc:series.measurements[0].timestamp},
		unannotated:{intervalCount:0,energyKwh:null,averagePowerKw:null,maximumPowerKw:null,peakIntervalEndUtc:null}
	}}))};
}

test('calculated summaries preserve decimal strings and explicit quality subsets', async()=>{
	const {getDailyMeasurements}=await import('../src/lib/api/client.ts');
	const body=calculatedDay();
	assert.deepEqual(await getDailyMeasurements(1,body.date,jsonFetch(body)),body);
});

test('calculated summaries reject inconsistent counts, units, peaks and coverage',async()=>{
	const {getDailyMeasurements}=await import('../src/lib/api/client.ts');
	for(const change of [
		(b:ReturnType<typeof calculatedDay>)=>{b.series[0].analysis.coverage.usableIntervals=97;},
		(b:ReturnType<typeof calculatedDay>)=>{b.series[0].analysis.coverage.status='complete';},
		(b:ReturnType<typeof calculatedDay>)=>{b.series[0].analysis.available.peakIntervalEndUtc=b.startUtc;},
		(b:ReturnType<typeof calculatedDay>)=>{b.series[0].analysis.available.energyKwh='NaN';},
		(b:ReturnType<typeof calculatedDay>)=>{b.series[0].analysis.unannotated.energyKwh='0' as never;},
	]){
		const body=calculatedDay();change(body);
		await assert.rejects(getDailyMeasurements(1,body.date,jsonFetch(body)),ApiError);
	}
});

test('matched balance validates empty and signed balance semantics',async()=>{
	const {getDailyMeasurements}=await import('../src/lib/api/client.ts');
	const body=dayFixture();
	const empty={intervalCount:0,importEnergyKwh:null,exportEnergyKwh:null,netImportKwh:null,direction:'unavailable'};
	const balance={valueBasis:'matchedIntervals',expectedIntervals:96,matchedIntervals:0,complete:false,annotatedIntervals:0,available:empty,unannotated:empty};
	assert.deepEqual((await getDailyMeasurements(1,body.date,jsonFetch({...body,energyBalance:balance}))).energyBalance,balance);
	await assert.rejects(getDailyMeasurements(1,body.date,jsonFetch({...body,energyBalance:{...balance,complete:true}})),ApiError);
	const one={intervalCount:1,importEnergyKwh:'1',exportEnergyKwh:'2',netImportKwh:'-1',direction:'netExport'};
	const partial={...balance,matchedIntervals:1,available:one,unannotated:one};
	assert.deepEqual((await getDailyMeasurements(1,body.date,jsonFetch({...body,energyBalance:partial}))).energyBalance,partial);
	await assert.rejects(getDailyMeasurements(1,body.date,jsonFetch({...body,energyBalance:{...partial,available:{...one,direction:'netImport'}}})),ApiError);
});

function availabilityFixture(){
	return {meter:{id:1,name:'SE Demo 01'},timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',firstDate:'2024-11-14',lastDate:'2026-11-27',series:[{readingType:'energy-import',label:'Odjem',firstDate:'2024-11-14',lastDate:'2026-11-27',firstIntervalStartUtc:'2024-11-13T23:00:00Z',lastIntervalEndUtc:'2026-11-27T23:00:00Z'}]};
}

test('availability preserves supported date bounds and an empty meter without inventing a date',async()=>{
	const {getMeterAvailability}=await import('../src/lib/api/client.ts');const body=availabilityFixture();
	assert.deepEqual(await getMeterAvailability(1,jsonFetch(body)),body);
	const empty={...body,firstDate:null,lastDate:null,series:[]};assert.deepEqual(await getMeterAvailability(1,jsonFetch(empty)),empty);
	await assert.rejects(getMeterAvailability(1,jsonFetch({...body,lastDate:'2026-11-28'})),ApiError);
	await assert.rejects(getMeterAvailability(1,jsonFetch({...body,meter:{id:4,name:'Other'}})),ApiError);
});

function periodFixture(){
	const d=calculatedDay();const source=d.series[0];
	const series=[{...source,readingType:'import',quantity:'energy',direction:'import',unit:'kWh'}, {...source,readingType:'export',quantity:'energy',direction:'export',unit:'kWh'}, {...source,readingType:'power',quantity:'power',direction:'import',unit:'kW',analysis:{...source.analysis,available:{...source.analysis.available,energyKwh:null}}}].map(({measurements,summary,...s})=>s);
	const empty={intervalCount:0,importEnergyKwh:null,exportEnergyKwh:null,netImportKwh:null,direction:'unavailable'};
	const energyBalance={valueBasis:'matchedIntervals',expectedIntervals:96,matchedIntervals:1,complete:false,annotatedIntervals:1,available:{intervalCount:1,importEnergyKwh:source.measurements[0].value,exportEnergyKwh:source.measurements[0].value,netImportKwh:'0',direction:'balanced'},unannotated:empty};
	const summary={series,energyBalance};
	return {meter:d.meter,from:d.date,to:d.date,timezone:d.timezone,intervalMinutes:15,timestampMeaning:'intervalEnd',resolution:'day',startUtc:d.startUtc,endUtc:d.endUtc,summary,buckets:[{label:d.date,startUtc:d.startUtc,endUtc:d.endUtc,calendarPartial:false,...summary}]};
}

test('period analytics returns typed bounded aggregate buckets without raw readings',async()=>{
	const {getPeriodAnalytics}=await import('../src/lib/api/client.ts');const body=periodFixture();
	const fetcher:typeof fetch=async(path)=>{assert.equal(path,'/api/meters/1/analytics?from=2026-11-27&to=2026-11-27&resolution=day');return new Response(JSON.stringify(body));};
	assert.deepEqual(await getPeriodAnalytics(1,body.from,body.to,'day',fetcher),body);
});

test('period analytics rejects nonconsecutive buckets, wrong units and invalid ranges',async()=>{
	const {getPeriodAnalytics}=await import('../src/lib/api/client.ts');
	for(const change of [
		(b:ReturnType<typeof periodFixture>)=>{b.buckets[0].startUtc='2026-11-26T23:15:00Z';},
		(b:ReturnType<typeof periodFixture>)=>{b.buckets[0].series[0].unit='kW';},
		(b:ReturnType<typeof periodFixture>)=>{b.buckets=[];},
	]){const body=periodFixture();change(body);await assert.rejects(getPeriodAnalytics(1,body.from,body.to,'day',jsonFetch(body)),ApiError);}
	await assert.rejects(getPeriodAnalytics(1,'2026-02-30','2026-03-01'),ApiError);
	await assert.rejects(getPeriodAnalytics(1,'2020-01-01','2026-01-01'),ApiError);
});

function comparisonFixture(){
 return {meterId:1,from:'2026-11-27',to:'2026-11-27',previousFrom:'2026-11-26',previousTo:'2026-11-26',sameDuration:true,
  metrics:['importEnergy','exportEnergy','netImport','averagePower','maximumPower'].map((key,i)=>({key,unit:i>2?'kW':'kWh',current:'9007199254740993.00000000000000000001',previous:'9007199254740993',change:{difference:'0.00000000000000000001',percentChange:'0',percentUnavailableReason:null},currentComplete:true,previousComplete:true,hasAnnotations:false}))};
}
test('period comparison preserves exact changes, quality and missing percentage semantics',async()=>{
 const {getPeriodComparison}=await import('../src/lib/api/client.ts');const body=comparisonFixture();
 const result=await getPeriodComparison(1,body.from,body.to,body.previousFrom,body.previousTo,jsonFetch(body));assert.deepEqual(result,body);
 const empty={...body,metrics:body.metrics.map(m=>({...m,current:null,change:null,currentComplete:false}))};
 assert.deepEqual(await getPeriodComparison(1,body.from,body.to,body.previousFrom,body.previousTo,jsonFetch(empty)),empty);
 const zero={...body,metrics:body.metrics.map(m=>({...m,previous:'0',change:{difference:m.current,percentChange:null,percentUnavailableReason:'nonPositiveBaseline'}}))};
 assert.deepEqual(await getPeriodComparison(1,body.from,body.to,body.previousFrom,body.previousTo,jsonFetch(zero)),zero);
});
test('period comparison rejects mismatched periods, roles, units and contradictory missing values',async()=>{
 const {getPeriodComparison}=await import('../src/lib/api/client.ts');
 for(const change of [
  (b:ReturnType<typeof comparisonFixture>)=>{b.meterId=4;},
  (b:ReturnType<typeof comparisonFixture>)=>{b.previousFrom='2026-11-25';},
  (b:ReturnType<typeof comparisonFixture>)=>{b.metrics[0].unit='kW';},
  (b:ReturnType<typeof comparisonFixture>)=>{b.metrics[0].key='netImport';},
  (b:ReturnType<typeof comparisonFixture>)=>{b.metrics[0].current=null as never;},
  (b:ReturnType<typeof comparisonFixture>)=>{b.metrics[0].change.difference='NaN';},
 ]){const b=comparisonFixture();change(b);await assert.rejects(getPeriodComparison(1,'2026-11-27','2026-11-27','2026-11-26','2026-11-26',jsonFetch(b)),ApiError);}
 await assert.rejects(getPeriodComparison(1,'2026-11-27','2026-11-27','2020-01-01','2026-01-01'),ApiError);
});
