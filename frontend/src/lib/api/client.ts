import {insightDefinitions} from '../insights.ts';
import type { PeriodComparison, MeterAvailability, PeriodAnalytics, AnalyticsResolution, AnalyticSeries, SeriesAnalysis, EnergyBalance, DailyMeasurements, MeasurementSeries, Meter } from '#lib/types/energy.js';

export interface HealthResponse {
	status: 'ok';
}

export class ApiError extends Error {
	readonly status: number | undefined;

	constructor(message: string, status?: number) {
		super(message);
		this.name = 'ApiError';
		this.status = status;
	}
}

type Fetcher = typeof fetch;

async function request(path: string, fetcher: Fetcher, signal?: AbortSignal, payload?: Record<string,unknown>, timeoutMs=8_000): Promise<unknown> {
	const timeout = AbortSignal.timeout(timeoutMs);
	const requestSignal = signal ? AbortSignal.any([signal, timeout]) : timeout;

	try {
		const response = await fetcher(path, {
			headers: { Accept: 'application/json', ...(payload===undefined?{}:{'Content-Type':'application/json'}) },
			...(payload===undefined?{}:{method:'POST',body:JSON.stringify(payload)}),
			signal: requestSignal,
			cache: 'no-store'
		});

		if (!response.ok) {
			if (path.endsWith('/report-prepare')) {
				let detail: unknown;
				try { detail = await response.json(); } catch { detail = null; }
				if (isRecord(detail) && typeof detail.error === 'string') throw new ApiError(detail.error, response.status);
			}
			throw new ApiError(`Zahteva ni uspela (HTTP ${response.status}).`, response.status);
		}

		try {
			return await response.json();
		} catch {
			throw new ApiError('Backend ni vrnil veljavnega odgovora JSON.');
		}
	} catch (error) {
		if (error instanceof ApiError) throw error;
		if (signal?.aborted) throw error;
		if (timeout.aborted) throw new ApiError(timeoutMs===8_000?'Strežnik se ni odzval v osmih sekundah.':'Priprava poročila je trajala predolgo. Izberite krajše obdobje.');
		throw new ApiError('Povezava s strežnikom ni na voljo. Preverite, ali strežnik deluje.');
	}
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export async function getHealth(fetcher: Fetcher = fetch, signal?: AbortSignal): Promise<HealthResponse> {
	const data = await request('/api/health', fetcher, signal);
	if (!isRecord(data) || data.status !== 'ok') {
		throw new ApiError('Odgovor /api/health nima pričakovanega statusa.');
	}
	return { status: 'ok' };
}

export async function getMeters(fetcher: Fetcher = fetch, signal?: AbortSignal): Promise<Meter[]> {
	const data = await request('/api/meters', fetcher, signal);
	if (!Array.isArray(data)) throw new ApiError('Odgovor /api/meters mora biti seznam merilnih mest.');

	const ids = new Set<number>();
	return data.map((item: unknown) => {
		if (!isRecord(item) || typeof item.id !== 'number' || !Number.isInteger(item.id)
			|| item.id < 0 || item.id > 4_294_967_295 || typeof item.name !== 'string' || !item.name.trim()) {
			throw new ApiError('Pri merilnem mestu manjka veljaven številčni identifikator (id) ali ime (name).');
		}
		if (ids.has(item.id)) throw new ApiError('Backend je vrnil podvojene identifikatorje merilnih mest.');
		ids.add(item.id);
		const source = item.source === 'demo' || item.source === 'mojElektro' || item.source === 'mojElektroFile' ? item.source : undefined;
		return { id: item.id, name: item.name, ...(source ? { source } : {}) };
	});
}

function isUtcTimestamp(value: unknown): value is string {
	return typeof value === 'string' && /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:\.\d+)?Z$/.test(value)
		&& Number.isFinite(Date.parse(value));
}

function parseAnalysis(value: unknown, expected: number, intervalSeconds: number, quantity: string, start: number, end: number, receivedReadings: number): SeriesAnalysis | null {
	if (value === undefined || value === null) return null;
	const bad = () => new ApiError('Računski povzetek nima pričakovane oblike.');
	const count = (v: unknown) => typeof v === 'number' && Number.isSafeInteger(v) && v >= 0;
	const decimal = (v: unknown) => typeof v === 'string' && /^\d+(?:\.\d+)?$/.test(v) && Number.isFinite(Number(v));
	if (!isRecord(value) || quantity === 'unknown' || value.valueBasis !== 'availableIntervals'
		|| !['unannotated','annotationsUnclassified'].includes(String(value.qualityStatus)) || value.divisionDecimalPlaces !== 12 || !isRecord(value.coverage)) throw bad();
	const c = value.coverage;
	for (const key of ['expectedIntervals','receivedIntervals','usableIntervals','missingIntervals','duplicateIntervals','invalidReadings','annotatedIntervals','unannotatedIntervals','coveredSeconds']) if (!count(c[key])) throw bad();
	if (c.expectedIntervals !== expected || Number(c.receivedIntervals) > receivedReadings || Number(c.invalidReadings) > receivedReadings || Number(c.receivedIntervals) > expected || Number(c.usableIntervals) > Number(c.receivedIntervals)
		|| c.missingIntervals !== expected - Number(c.receivedIntervals) || Number(c.duplicateIntervals) > Number(c.receivedIntervals)
		|| Number(c.annotatedIntervals) + Number(c.unannotatedIntervals) !== c.usableIntervals || c.coveredSeconds !== Number(c.usableIntervals) * intervalSeconds
		|| !['empty','partial','complete'].includes(String(c.status))) throw bad();
	const coverageStatus = c.usableIntervals === 0 ? 'empty' : c.usableIntervals === expected && c.invalidReadings === 0 ? 'complete' : 'partial';
	if (c.status !== coverageStatus) throw bad();
	for (const key of ['receivedPercent','usablePercent']) if (!decimal(c[key]) || Number(c[key]) > 100) throw bad();
	for (const [key,n] of [['available',c.usableIntervals],['unannotated',c.unannotatedIntervals]] as const) {
		const v = value[key];
		if (!isRecord(v) || v.intervalCount !== n) throw bad();
		if (n === 0) { if ([v.energyKwh,v.averagePowerKw,v.maximumPowerKw,v.peakIntervalEndUtc].some(x=>x!==null)) throw bad(); }
		else if (!(quantity === 'energy' ? decimal(v.energyKwh) : v.energyKwh === null) || !decimal(v.averagePowerKw) || !decimal(v.maximumPowerKw)
			|| !isUtcTimestamp(v.peakIntervalEndUtc) || Date.parse(v.peakIntervalEndUtc) <= start || Date.parse(v.peakIntervalEndUtc) > end
			|| (Date.parse(v.peakIntervalEndUtc) - start) % (intervalSeconds * 1000) !== 0) throw bad();
	}
	return value as unknown as SeriesAnalysis;
}

function parseBalance(value: unknown, expected: number, series: Pick<MeasurementSeries, 'quantity'|'direction'|'analysis'>[]): EnergyBalance | null {
	if (value === undefined || value === null) return null;
	const bad = () => new ApiError('Energetska razlika nima pričakovane oblike.');
	const completeSources = ['import','export'].every(direction => series.find(s => s.quantity==='energy' && s.direction===direction)?.analysis?.coverage.status==='complete');
	if (!isRecord(value) || value.valueBasis !== 'matchedIntervals' || value.expectedIntervals !== expected
		|| typeof value.matchedIntervals !== 'number' || !Number.isInteger(value.matchedIntervals) || value.matchedIntervals < 0 || value.matchedIntervals > expected
		|| value.complete !== (value.matchedIntervals === expected && completeSources) || typeof value.annotatedIntervals !== 'number' || !Number.isInteger(value.annotatedIntervals)
		|| value.annotatedIntervals < 0 || value.annotatedIntervals > value.matchedIntervals) throw bad();
	for (const [key,n] of [['available',value.matchedIntervals],['unannotated',value.matchedIntervals-value.annotatedIntervals]] as const) {
		const v=value[key];
		if (!isRecord(v) || v.intervalCount!==n || !['unavailable','netImport','netExport','balanced'].includes(String(v.direction))) throw bad();
		if (n===0) { if (v.direction!=='unavailable' || [v.importEnergyKwh,v.exportEnergyKwh,v.netImportKwh].some(x=>x!==null)) throw bad(); }
		else {
			for (const name of ['importEnergyKwh','exportEnergyKwh','netImportKwh']) if (typeof v[name]!=='string' || !/^-?\d+(?:\.\d+)?$/.test(String(v[name])) || !Number.isFinite(Number(v[name]))) throw bad();
			if (String(v.importEnergyKwh).startsWith('-') || String(v.exportEnergyKwh).startsWith('-')) throw bad();
			const net=String(v.netImportKwh);
			const direction=/^-?0+(?:\.0+)?$/.test(net) ? 'balanced' : net.startsWith('-') ? 'netExport' : 'netImport';
			if (v.direction!==direction) throw bad();
		}
	}
	return value as unknown as EnergyBalance;
}

export async function getDailyMeasurements(
	meterId: number,
	date: string,
	fetcher: Fetcher = fetch,
	signal?: AbortSignal
): Promise<DailyMeasurements> {
	if (!Number.isInteger(meterId) || meterId < 1 || meterId > 4_294_967_295
		|| !/^\d{4}-\d{2}-\d{2}$/.test(date) || date < '1000-01-01' || date > '9999-12-30'
		|| !Number.isFinite(Date.parse(`${date}T00:00:00Z`))
		|| new Date(`${date}T00:00:00Z`).toISOString().slice(0, 10) !== date) {
		throw new ApiError('Izberite veljavno merilno mesto in datum.');
	}
	const data = await request(`/api/meters/${meterId}/measurements?${new URLSearchParams({ date })}`, fetcher, signal);
	const invalid = () => new ApiError('Odgovor meritev nima pričakovane oblike.');
	if (!isRecord(data) || !isRecord(data.meter) || data.meter.id !== meterId
		|| typeof data.meter.name !== 'string' || !data.meter.name.trim() || data.date !== date
		|| data.timezone !== 'Europe/Ljubljana' || data.timestampMeaning !== 'intervalEnd' || !Number.isInteger(data.intervalMinutes)
		|| Number(data.intervalMinutes) < 1 || Number(data.intervalMinutes) > 1440
		|| !isUtcTimestamp(data.startUtc) || !isUtcTimestamp(data.endUtc) || !Array.isArray(data.series)) throw invalid();
	const start = Date.parse(data.startUtc);
	const end = Date.parse(data.endUtc);
	if (end <= start || end - start > 26 * 3_600_000 || (end-start) % (Number(data.intervalMinutes)*60_000) !== 0) throw invalid();
	const types = new Set<string>();
	const series: MeasurementSeries[] = data.series.map((item: unknown) => {
		if (!isRecord(item) || typeof item.readingType !== 'string' || !item.readingType.trim()
			|| types.has(item.readingType) || typeof item.label !== 'string' || !item.label.trim()
			|| !(item.unit === null || typeof item.unit === 'string' && item.unit.trim())
			|| !['energy', 'power', 'unknown'].includes(String(item.quantity))
			|| !['import', 'export', 'unknown'].includes(String(item.direction))
			|| !Array.isArray(item.measurements)) throw invalid();
		types.add(item.readingType);
		const ids = new Set<string>();
		let previous = -Infinity;
		const measurements = item.measurements.map((row: unknown) => {
			if (!isRecord(row) || typeof row.id !== 'string' || !/^\d+$/.test(row.id) || ids.has(row.id)
				|| !isUtcTimestamp(row.timestamp) || typeof row.value !== 'string'
				|| !/^-?\d+(?:\.\d+)?$/.test(row.value) || !Number.isFinite(Number(row.value))
				|| typeof row.hasQualityFlags !== 'boolean' || !('readingQualities' in row)) throw invalid();
			const timestamp = Date.parse(row.timestamp);
			if (timestamp <= start || timestamp > end || timestamp < previous) throw invalid();
			previous = timestamp;
			ids.add(row.id);
			return { id: row.id, timestamp: row.timestamp, value: row.value,
				hasQualityFlags: row.hasQualityFlags, readingQualities: row.readingQualities };
		});
		if (!isRecord(item.summary) || item.summary.count !== measurements.length
			|| !Number.isInteger(item.summary.qualityFlagCount) || Number(item.summary.qualityFlagCount) < 0
			|| Number(item.summary.qualityFlagCount) > measurements.length
			|| !(item.summary.maximum === null && measurements.length === 0
				|| measurements.length > 0 && typeof item.summary.maximum === 'string'
				&& /^-?\d+(?:\.\d+)?$/.test(item.summary.maximum) && Number.isFinite(Number(item.summary.maximum)))) throw invalid();
		const summary = { count: Number(item.summary.count), qualityFlagCount: Number(item.summary.qualityFlagCount), maximum: item.summary.maximum as string | null };

		return { readingType: item.readingType, label: item.label, unit: item.unit,
			quantity: item.quantity, direction: item.direction, measurements, summary, analysis: parseAnalysis(item.analysis, (end-start)/(Number(data.intervalMinutes)*60_000), Number(data.intervalMinutes)*60, String(item.quantity), start, end, measurements.length) } as MeasurementSeries;
	});
	return { meter: { id: meterId, name: data.meter.name }, date, timezone: data.timezone,
		intervalMinutes: Number(data.intervalMinutes), timestampMeaning: 'intervalEnd', startUtc: data.startUtc, endUtc: data.endUtc, series, energyBalance: parseBalance(data.energyBalance, (end-start)/(Number(data.intervalMinutes)*60_000), series) };
}


function calendarDate(value:unknown):value is string {
	return typeof value==='string' && /^\d{4}-\d{2}-\d{2}$/.test(value) && value>='1000-01-01' && value<='9999-12-30'
		&& Number.isFinite(Date.parse(`${value}T00:00:00Z`)) && new Date(`${value}T00:00:00Z`).toISOString().slice(0,10)===value;
}
export async function getMeterAvailability(meterId:number,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<MeterAvailability>{
	if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295)throw new ApiError('Izberite veljavno merilno mesto.');
	const data=await request(`/api/meters/${meterId}/availability`,fetcher,signal);const bad=()=>new ApiError('Razpoložljivost meritev nima pričakovane oblike.');
	if(!isRecord(data)||!isRecord(data.meter)||data.meter.id!==meterId||typeof data.meter.name!=='string'||!data.meter.name.trim()||data.timezone!=='Europe/Ljubljana'||data.intervalMinutes!==15||data.timestampMeaning!=='intervalEnd'||!Array.isArray(data.series))throw bad();
	const types=new Set<string>();
	for(const s of data.series){
		if(!isRecord(s)||typeof s.readingType!=='string'||!s.readingType.trim()||types.has(s.readingType)||typeof s.label!=='string'||!s.label.trim()
			||!calendarDate(s.firstDate)||!calendarDate(s.lastDate)||s.firstDate>s.lastDate||!isUtcTimestamp(s.firstIntervalStartUtc)||!isUtcTimestamp(s.lastIntervalEndUtc)||Date.parse(s.firstIntervalStartUtc)>=Date.parse(s.lastIntervalEndUtc))throw bad();types.add(s.readingType);
	}
	if(data.series.length===0){if(data.firstDate!==null||data.lastDate!==null)throw bad();}
	else if(!calendarDate(data.firstDate)||!calendarDate(data.lastDate)||data.firstDate!==data.series.map(s=>s.firstDate).sort()[0]||data.lastDate!==data.series.map(s=>s.lastDate).sort().at(-1))throw bad();
	return data as unknown as MeterAvailability;
}

function parseAnalyticsSummary(value:unknown,start:number,end:number){
 const bad=()=>new ApiError('Povzetek obdobja nima pričakovane oblike.');
		if(!isRecord(value)||!Array.isArray(value.series)||value.series.length!==3||!Number.isFinite(start)||!Number.isFinite(end)||end<=start||(end-start)%900000!==0)throw bad();
		const seen=new Set<string>();
		const roles=new Set<string>();
		const series=value.series.map((s:unknown)=>{
			if(!isRecord(s)||typeof s.readingType!=='string'||!s.readingType.trim()||seen.has(s.readingType)||typeof s.label!=='string'||!s.label.trim()||!['energy','power'].includes(String(s.quantity))||!['import','export'].includes(String(s.direction))||s.unit!==(s.quantity==='energy'?'kWh':'kW'))throw bad();seen.add(s.readingType);
			const role=`${s.quantity}:${s.direction}`;if(roles.has(role)||!['energy:import','energy:export','power:import'].includes(role))throw bad();roles.add(role);
			const analysis=parseAnalysis(s.analysis,(end-start)/900000,900,String(s.quantity),start,end,Number.MAX_SAFE_INTEGER);if(!analysis)throw bad();
			return {...s,analysis} as unknown as AnalyticSeries;
		});
		const energyBalance=parseBalance(value.energyBalance,(end-start)/900000,series);if(!energyBalance)throw bad();
		return {series,energyBalance};
}

export async function getPeriodAnalytics(meterId:number,from:string,to:string,resolution:AnalyticsResolution='day',fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<PeriodAnalytics>{
	if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||!['hour','day','month'].includes(resolution)||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberite veljavno obdobje do 1096 dni in časovno skupino.');
	const data=await request(`/api/meters/${meterId}/analytics?${new URLSearchParams({from,to,resolution})}`,fetcher,signal);const bad=()=>new ApiError('Povzetek obdobja nima pričakovane oblike.');
	if(!isRecord(data)||!isRecord(data.meter)||data.meter.id!==meterId||typeof data.meter.name!=='string'||!data.meter.name.trim()||data.from!==from||data.to!==to||data.resolution!==resolution||data.timezone!=='Europe/Ljubljana'||data.intervalMinutes!==15||data.timestampMeaning!=='intervalEnd'||!isUtcTimestamp(data.startUtc)||!isUtcTimestamp(data.endUtc)||!Array.isArray(data.buckets)||data.buckets.length<1||data.buckets.length>800)throw bad();
	const parseSummary=parseAnalyticsSummary;
	const start=Date.parse(data.startUtc),end=Date.parse(data.endUtc);const summary=parseSummary(data.summary,start,end);let previous=start;
	const buckets=data.buckets.map((b:unknown)=>{
		if(!isRecord(b)||typeof b.label!=='string'||!b.label.trim()||typeof b.calendarPartial!=='boolean'||!isUtcTimestamp(b.startUtc)||!isUtcTimestamp(b.endUtc)||Date.parse(b.startUtc)!==previous||Date.parse(b.endUtc)>end)throw bad();
		const parsed=parseSummary(b,Date.parse(b.startUtc),Date.parse(b.endUtc));previous=Date.parse(b.endUtc);
		return {label:b.label,startUtc:b.startUtc,endUtc:b.endUtc,calendarPartial:b.calendarPartial,...parsed};
	});
	if(previous!==end)throw bad();
	return {meter:{id:meterId,name:data.meter.name},from,to,timezone:'Europe/Ljubljana',intervalMinutes:15,timestampMeaning:'intervalEnd',resolution,startUtc:data.startUtc,endUtc:data.endUtc,summary,buckets};
}

export async function getPeriodComparison(meterId:number,from:string,to:string,previousFrom:string,previousTo:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<PeriodComparison>{
    if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||!calendarDate(previousFrom)||!calendarDate(previousTo)||to<from||previousTo<previousFrom||[ [from,to],[previousFrom,previousTo] ].some(([a,b])=>(Date.parse(b)-Date.parse(a))/86400000+1>1096))throw new ApiError('Izberite dve veljavni obdobji do 1096 dni.');
    const data=await request(`/api/meters/${meterId}/comparison?${new URLSearchParams({from,to,previousFrom,previousTo})}`,fetcher,signal);
    const bad=()=>new ApiError('Primerjava obdobij nima pričakovane oblike.');
    const decimal=(v:unknown)=>typeof v==='string' && /^-?\d+(?:\.\d+)?$/.test(v) && Number.isFinite(Number(v));
    if(!isRecord(data)||data.meterId!==meterId||data.from!==from||data.to!==to||data.previousFrom!==previousFrom||data.previousTo!==previousTo||typeof data.sameDuration!=='boolean'||!Array.isArray(data.metrics)||data.metrics.length!==5)throw bad();
    const keys=['importEnergy','exportEnergy','netImport','averagePower','maximumPower'];
    for(const [i,m] of data.metrics.entries()){
        if(!isRecord(m)||m.key!==keys[i]||m.unit!==(i>2?'kW':'kWh')||typeof m.currentComplete!=='boolean'||typeof m.previousComplete!=='boolean'||typeof m.hasAnnotations!=='boolean'||!(m.current===null||decimal(m.current))||!(m.previous===null||decimal(m.previous)))throw bad();
        if(m.current===null||m.previous===null){if(m.change!==null)throw bad();}
        else if(!isRecord(m.change)||!decimal(m.change.difference)||!(m.change.percentChange===null?m.change.percentUnavailableReason==='nonPositiveBaseline':decimal(m.change.percentChange)&&m.change.percentUnavailableReason===null))throw bad();
    }
    return data as unknown as PeriodComparison;
}

export async function getTypicalProfile(meterId:number,from:string,to:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').TypicalProfile>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberite veljavno obdobje do 1096 dni.');
 const data=await request(`/api/meters/${meterId}/profile?${new URLSearchParams({from,to})}`,fetcher,signal);
 const bad=()=>new ApiError('Tipičen dnevni profil nima pričakovane oblike.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const decimal=(v:unknown)=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 if(!isRecord(data)||!isRecord(data.meter)||data.meter.id!==meterId||typeof data.meter.name!=='string'||!data.meter.name.trim()||data.from!==from||data.to!==to||data.timezone!=='Europe/Ljubljana'||data.intervalMinutes!==15||data.valueBasis!=='coveredIntervals'||data.divisionDecimalPlaces!==12||!Array.isArray(data.groups)||data.groups.length!==2)throw bad();
 const days=[0,0];for(let time=Date.parse(from);time<=Date.parse(to);time+=86400000){const day=new Date(time).getUTCDay();days[day===0||day===6?1:0]++;}
 for(const [index,g] of data.groups.entries()){
  if(!isRecord(g)||g.kind!==(index===0?'weekday':'weekend')||g.dayCount!==days[index]||!Array.isArray(g.hours)||g.hours.length!==24)throw bad();
  for(const [hour,h] of g.hours.entries()){
   if(!isRecord(h)||h.hour!==hour||!count(h.expectedIntervals)||h.expectedIntervals>days[index]*8||h.expectedIntervals%4!==0||days[index]===0&&h.expectedIntervals!==0)throw bad();
   for(const direction of ['import','export']){
    const v=h[direction];if(!isRecord(v)||!count(v.usableIntervals)||v.usableIntervals>h.expectedIntervals||!count(v.annotatedIntervals)||v.annotatedIntervals>v.usableIntervals||!count(v.contributingDays)||v.contributingDays>days[index]||v.contributingDays>v.usableIntervals)throw bad();
    if(v.usableIntervals===0){if(v.energyKwh!==null||v.averagePowerKw!==null||v.contributingDays!==0||v.annotatedIntervals!==0)throw bad();}
    else if(!decimal(v.energyKwh)||!decimal(v.averagePowerKw)||v.contributingDays===0)throw bad();
    if(h.expectedIntervals===0?v.coveragePercent!==null:!decimal(v.coveragePercent)||Number(v.coveragePercent)>100)throw bad();
   }
  }
 }
 return data as unknown as import('#lib/types/energy.js').TypicalProfile;
}

export async function getDurationCurve(meterId:number,from:string,to:string,thresholdKw='5',fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').DurationCurve>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!/^\d{1,22}(?:\.\d{1,20})?$/.test(thresholdKw))throw new ApiError('Izberite veljavno obdobje in nenegativen prag v kW.');
 const d=await request(`/api/meters/${meterId}/duration?${new URLSearchParams({from,to,thresholdKw})}`,fetcher,signal);
 const bad=()=>new ApiError('Krivulja trajanja nima pričakovane oblike.');
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const normalized=(v:string)=>{const [w,f='']=v.split('.');const fraction=f.replace(/0+$/,'');return (w.replace(/^0+(?=\d)/,'')||'0')+(fraction?'.'+fraction:'');};
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.timestampMeaning!=='intervalEnd'||d.valueBasis!=='usableIntervals'||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc)||!Array.isArray(d.series)||d.series.length!==2)throw bad();
 const start=Date.parse(d.startUtc),end=Date.parse(d.endUtc),expected=(end-start)/900000;
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const time=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 if(!Number.isInteger(expected)||expected<1||localDate(start)!==from||localDate(end-1)!==to||time(start)!=='00:00:00'||time(end)!=='00:00:00')throw bad();
 const compare=(a:string,b:string)=>{const [ai,af='']=normalized(a).split('.'),[bi,bf='']=normalized(b).split('.');if(ai.length!==bi.length)return ai.length>bi.length?1:-1;if(ai!==bi)return ai>bi?1:-1;const length=Math.max(af.length,bf.length),x=af.padEnd(length,'0'),y=bf.padEnd(length,'0');return x===y?0:x>y?1:-1;};
 const bounds=(r:Record<string,unknown>)=>{if(!isUtcTimestamp(r.startUtc)||!isUtcTimestamp(r.endUtc))throw bad();const a=Date.parse(r.startUtc),b=Date.parse(r.endUtc);if(a<start||b>end||b<=a||(a-start)%900000!==0||(b-start)%900000!==0)throw bad();return [a,b];};
 for(const [index,s] of d.series.entries()){
  if(!isRecord(s)||s.direction!==(index===0?'import':'export')||!count(s.sourceLevelCount)||typeof s.sampled!=='boolean'||!Array.isArray(s.points)||s.points.length>257)throw bad();
  const a=parseAnalysis(s.analysis,expected,900,'energy',start,end,Number.MAX_SAFE_INTEGER);if(!a)throw bad();const n=a.coverage.usableIntervals;
  if(s.sourceLevelCount>n||(s.sampled?s.points.length>=s.sourceLevelCount:s.points.length!==s.sourceLevelCount))throw bad();
  if(n===0?(s.sourceLevelCount!==0||s.points.length!==0):s.sourceLevelCount<1)throw bad();
  let previous=0,power=Infinity;
  for(const p of s.points){
   if(!isRecord(p)||!decimal(p.powerKw)||Number(p.powerKw)>power||!count(p.atOrAboveIntervals)||p.atOrAboveIntervals<=previous||p.atOrAboveIntervals>n||!decimal(p.hours)||Number(p.hours)!==p.atOrAboveIntervals/4||!decimal(p.percent)||Number(p.percent)>100)throw bad();
   previous=p.atOrAboveIntervals;power=Number(p.powerKw);
  }
  if(n>0&&(previous!==n||Number(s.points.at(-1)?.percent)!==100||s.points[0]?.powerKw!==a.available.maximumPowerKw))throw bad();
  const t=s.threshold;
  if(!isRecord(t)||!decimal(t.powerKw)||normalized(t.powerKw)!==normalized(thresholdKw)||!count(t.aboveIntervals)||t.aboveIntervals>n)throw bad();
  if(n===0){if(t.aboveIntervals!==0||t.aboveHours!==null||t.abovePercent!==null)throw bad();}
  else if(!decimal(t.aboveHours)||Number(t.aboveHours)!==t.aboveIntervals/4||!decimal(t.abovePercent)||Number(t.abovePercent)>100)throw bad();
  if(n===0?t.energyKwh!==null:!decimal(t.energyKwh)||t.aboveIntervals===0&&compare(t.energyKwh,'0')!==0||t.aboveIntervals>0&&compare(t.energyKwh,'0')<=0)throw bad();
  const peaks=s.peaks;
  if(!isRecord(peaks)||peaks.limit!==20||peaks.truncated!==(n>20)||!count(peaks.maximumOccurrences)||!Array.isArray(peaks.items)||peaks.items.length!==Math.min(n,20)||peaks.maximumOccurrences>n||(n===0?peaks.maximumOccurrences!==0:peaks.maximumOccurrences<1))throw bad();
  let previousPower:string|null=null,previousEnd=0;
  const seen=new Set<string>();
  for(const p of peaks.items){
   if(!isRecord(p)||!decimal(p.energyKwh)||!decimal(p.powerKw)||typeof p.annotated!=='boolean')throw bad();const [a,b]=bounds(p);
   if(b-a!==900000||seen.has(String(p.endUtc))||previousPower!==null&&(compare(p.powerKw,previousPower)>0||compare(p.powerKw,previousPower)===0&&b<=previousEnd))throw bad();
   previousPower=p.powerKw;previousEnd=b;seen.add(String(p.endUtc));
  }
  if(n>0&&peaks.items[0].powerKw!==a.available.maximumPowerKw||n>0&&peaks.items[0].endUtc!==a.available.peakIntervalEndUtc||peaks.items.filter(p=>isRecord(p)&&p.powerKw===a.available.maximumPowerKw).length!==Math.min(Number(peaks.maximumOccurrences),Math.min(n,20)))throw bad();
  const runs=t.runs;
  if(!isRecord(runs)||runs.limit!==50||!count(runs.total)||runs.total>t.aboveIntervals||runs.truncated!==(runs.total>50)||!Array.isArray(runs.items)||runs.items.length!==Math.min(runs.total,50)||(runs.total===0)!==(t.aboveIntervals===0))throw bad();
  const run=(r:unknown)=>{
   if(!isRecord(r)||!count(r.intervals)||r.intervals<1||r.intervals>Number(t.aboveIntervals)||!count(r.annotatedIntervals)||r.annotatedIntervals>r.intervals||!decimal(r.hours)||Number(r.hours)!==r.intervals/4||!decimal(r.energyKwh)||compare(r.energyKwh,'0')<=0||!decimal(r.maximumPowerKw)||compare(r.maximumPowerKw,String(t.powerKw))<=0||!isUtcTimestamp(r.peakIntervalEndUtc))throw bad();
   const [a,b]=bounds(r),peak=Date.parse(r.peakIntervalEndUtc);if((b-a)/900000!==r.intervals||peak<=a||peak>b||(peak-a)%900000!==0)throw bad();return r;
  };
  if(runs.total===0){if(runs.longest!==null)throw bad();}else run(runs.longest);
  let previousRunEnd=-Infinity,sum=0;
  for(const item of runs.items){const r=run(item);if(Date.parse(String(r.startUtc))<=previousRunEnd)throw bad();previousRunEnd=Date.parse(String(r.endUtc));sum+=Number(r.intervals);const longest=runs.longest as Record<string,unknown>;if(Number(r.intervals)>Number(longest.intervals)||r.intervals===longest.intervals&&compare(String(r.maximumPowerKw),String(longest.maximumPowerKw))>0)throw bad();}
  if(sum>t.aboveIntervals||!runs.truncated&&sum!==t.aboveIntervals)throw bad();
  if(!runs.truncated&&runs.total>0&&!runs.items.some(r=>isRecord(r)&&['startUtc','endUtc','intervals','hours','energyKwh','maximumPowerKw','peakIntervalEndUtc','annotatedIntervals'].every(key=>r[key]===(runs.longest as Record<string,unknown>)[key])))throw bad();
 }
 return d as unknown as import('#lib/types/energy.js').DurationCurve;
}

export async function getSeasonalAnalytics(meterId:number,from:string,to:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').SeasonalAnalytics>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberite veljavno sezonsko obdobje do 1096 dni.');
 const d=await request(`/api/meters/${meterId}/seasons?${new URLSearchParams({from,to})}`,fetcher,signal);const bad=()=>new ApiError('Sezonski pregled nima pričakovane oblike.');
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||!Array.isArray(d.seasons)||d.seasons.length<1||d.seasons.length>13)throw bad();
 const decimal=(v:unknown)=>typeof v==='string'&&/^-?\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 let next=from;
 for(const w of d.seasons){
  if(!isRecord(w)||!['spring','summer','autumn','winter'].includes(String(w.kind))||typeof w.label!=='string'||!w.label.trim()||!calendarDate(w.from)||!calendarDate(w.to)||!calendarDate(w.seasonFrom)||!calendarDate(w.seasonTo)||w.from!==next||w.to<w.from||w.to>to||w.seasonFrom>w.from||w.seasonTo<w.to||typeof w.calendarPartial!=='boolean'||w.calendarPartial!==(w.from!==w.seasonFrom||w.to!==w.seasonTo)||typeof w.complete!=='boolean'||!isUtcTimestamp(w.startUtc)||!isUtcTimestamp(w.endUtc))throw bad();
  if(w.selectedDays!==(Date.parse(w.to)-Date.parse(w.from))/86400000+1||w.seasonDays!==(Date.parse(w.seasonTo)-Date.parse(w.seasonFrom))/86400000+1||Number(w.seasonDays)<89||Number(w.seasonDays)>92||!Number.isInteger(w.expectedSeasonIntervals)||Number(w.expectedSeasonIntervals)<Number(w.seasonDays)*96-8||Number(w.expectedSeasonIntervals)>Number(w.seasonDays)*96+8)throw bad();
  const months={spring:['03','06'],summer:['06','09'],autumn:['09','12'],winter:['12','03']}[w.kind as 'spring'|'summer'|'autumn'|'winter'];
  const year=Number(w.seasonFrom.slice(0,4));const seasonEnd=new Date(Date.UTC(year+(w.kind==='winter'?1:0),Number(months[1])-1,1));seasonEnd.setUTCDate(seasonEnd.getUTCDate()-1);
  if(w.seasonFrom!==`${year}-${months[0]}-01`||w.seasonTo!==seasonEnd.toISOString().slice(0,10))throw bad();
  const summary=parseAnalyticsSummary(w.summary,Date.parse(w.startUtc),Date.parse(w.endUtc));
  const i=summary.series.find(s=>s.quantity==='energy'&&s.direction==='import')!,e=summary.series.find(s=>s.quantity==='energy'&&s.direction==='export')!;
  if(Number(w.expectedSeasonIntervals)<i.analysis.coverage.expectedIntervals||w.complete!==(!w.calendarPartial&&i.analysis.coverage.status==='complete'&&e.analysis.coverage.status==='complete'&&summary.energyBalance.complete)||!isRecord(w.dailyAverage))throw bad();
  for(const [key,ready] of [['importKwh',i.analysis.coverage.status==='complete'],['exportKwh',e.analysis.coverage.status==='complete'],['netImportKwh',summary.energyBalance.complete]] as const){const v=w.dailyAverage[key];if(ready?!decimal(v):v!==null)throw bad();if(key!=='netImportKwh'&&typeof v==='string'&&v.startsWith('-'))throw bad();}
  const date=new Date(`${w.to}T00:00:00Z`);date.setUTCDate(date.getUTCDate()+1);next=date.toISOString().slice(0,10);
 }
 const last=d.seasons.at(-1);if(!isRecord(last)||last.to!==to)throw bad();
 return d as unknown as import('#lib/types/energy.js').SeasonalAnalytics;
}

export async function getEnergyFinance(meterId:number,from:string,to:string,importPrice:string,exportPrice:string,confirmed:boolean,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').EnergyFinance>{
 const rate=(v:string)=>/^\d{1,6}(?:\.\d{1,6})?$/.test(v);
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!rate(importPrice)||!rate(exportPrice)||!confirmed)throw new ApiError('Vnesite obe enotni ceni brez DDV in potrdite, da veljata za celotno obdobje.');
 const d=await request(`/api/meters/${meterId}/finance`,fetcher,signal,{from,to,model:'separateEnergy',priceBasis:'excludingVat',importPriceEurKwh:importPrice,exportPriceEurKwh:exportPrice,flatPricesConfirmed:true});
 const bad=()=>new ApiError('Finančni pregled nima pričakovane oblike.');
 const norm=(s:string)=>{const [w,f='']=s.split('.');return (w.replace(/^0+(?=\d)/,'')||'0')+(f.replace(/0+$/,'')?'.'+f.replace(/0+$/,''):'');};
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.model!=='separateEnergy'||d.priceBasis!=='excludingVat'||typeof d.importPriceEurKwh!=='string'||typeof d.exportPriceEurKwh!=='string'||!/^\d+(?:\.\d+)?$/.test(d.importPriceEurKwh)||!/^\d+(?:\.\d+)?$/.test(d.exportPriceEurKwh)||norm(d.importPriceEurKwh)!==norm(importPrice)||norm(d.exportPriceEurKwh)!==norm(exportPrice)||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc))throw bad();
 const s=parseAnalyticsSummary(d.summary,Date.parse(d.startUtc),Date.parse(d.endUtc));
 const ready=s.series.filter(s=>s.quantity==='energy').every(s=>s.analysis.coverage.status==='complete')&&s.energyBalance.complete;
 const v=d.valuation;if(!isRecord(v)||v.currency!=='EUR'||v.rounding!=='lineItemsHalfEven2'||v.status!==(ready?'ready':'incomplete'))throw bad();
 if(!ready){if(v.importCostEur!==null||v.exportValueEur!==null||v.balanceEur!==null||v.direction!=='unavailable')throw bad();}
 else {
  const money=(x:unknown):x is string=>typeof x==='string'&&/^-?\d+\.\d{2}$/.test(x);
  if(!money(v.importCostEur)||!money(v.exportValueEur)||!money(v.balanceEur)||v.importCostEur.startsWith('-')||v.exportValueEur.startsWith('-'))throw bad();
  const cents=(x:string)=>BigInt(x.replace('.',''));const net=cents(v.balanceEur);
  if(net!==cents(v.exportValueEur)-cents(v.importCostEur)||v.direction!==(net>0n?'positive':net<0n?'negative':'balanced'))throw bad();
 }
 return d as unknown as import('#lib/types/energy.js').EnergyFinance;
}

export async function getFinanceReport(meterId:number,input:import('#lib/types/energy.js').FinanceReportInput,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').FinanceReport>{
 const badInput=()=>new ApiError('Preverite način obračuna, potrditve in datume veljavnosti cen. Cena mora biti določena za vsak dan izbranega obdobja.');
 const nextDate=(v:string)=>{const d=new Date(`${v}T00:00:00Z`);d.setUTCDate(d.getUTCDate()+1);return d.toISOString().slice(0,10);};
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(input.from)||!calendarDate(input.to)||input.to<input.from||(Date.parse(input.to)-Date.parse(input.from))/86400000+1>1096||!['separateEnergy','periodNetting'].includes(input.model)||input.priceBasis!=='excludingVat'||!input.pricesConfirmed||!Array.isArray(input.pricePeriods)||!input.pricePeriods.length||input.pricePeriods.length>48||input.model==='periodNetting'&&(!input.billingPeriodConfirmed||input.pricePeriods.length!==1))throw badInput();
 let next=input.from;
 for(const p of input.pricePeriods){if(!calendarDate(p.from)||!calendarDate(p.to)||p.from!==next||p.to<p.from||p.to>input.to||!/^\d{1,6}(?:\.\d{1,6})?$/.test(p.importPriceEurKwh)||!/^\d{1,6}(?:\.\d{1,6})?$/.test(p.exportPriceEurKwh))throw badInput();next=nextDate(p.to);}
 if(input.pricePeriods.at(-1)?.to!==input.to)throw badInput();
 const d=await request(`/api/meters/${meterId}/finance-report`,fetcher,signal,{...input});const bad=()=>new ApiError('Finančni pregled nima pričakovane oblike.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^-?\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const money=(v:unknown):v is string=>typeof v==='string'&&/^-?\d+\.\d{2}$/.test(v);
 const cents=(v:string)=>BigInt(v.replace('.',''));
 const coverage=(v:unknown)=>{if(!isRecord(v))throw bad();for(const key of ['expectedIntervals','importIntervals','exportIntervals','matchedIntervals','importAnnotations','exportAnnotations','invalidReadings'])if(!count(v[key]))throw bad();if(Number(v.importIntervals)>Number(v.expectedIntervals)||Number(v.exportIntervals)>Number(v.expectedIntervals)||Number(v.matchedIntervals)>Math.min(Number(v.importIntervals),Number(v.exportIntervals))||Number(v.importAnnotations)>Number(v.importIntervals)||Number(v.exportAnnotations)>Number(v.exportIntervals))throw bad();return v as unknown as import('#lib/types/energy.js').ReportCoverage;};
 const complete=(c:import('#lib/types/energy.js').ReportCoverage)=>c.expectedIntervals>0&&c.invalidReadings===0&&c.importIntervals===c.expectedIntervals&&c.exportIntervals===c.expectedIntervals&&c.matchedIntervals===c.expectedIntervals;
 const energy=(e:unknown,c:import('#lib/types/energy.js').ReportCoverage)=>{if(!isRecord(e))throw bad();for(const [key,n] of [['importKwh',c.importIntervals],['exportKwh',c.exportIntervals],['netImportKwh',c.matchedIntervals]] as const)if(n===0?e[key]!==null:!decimal(e[key])||key!=='netImportKwh'&&String(e[key]).startsWith('-'))throw bad();};
 const valuation=(v:unknown,ready:boolean)=>{if(!isRecord(v)||v.status!==(ready?'ready':'incomplete')||v.currency!=='EUR'||v.rounding!=='lineItemsHalfEven2')throw bad();if(!ready){if(v.importCostEur!==null||v.exportValueEur!==null||v.balanceEur!==null||v.direction!=='unavailable')throw bad();}else{if(!money(v.importCostEur)||!money(v.exportValueEur)||!money(v.balanceEur)||v.importCostEur.startsWith('-')||v.exportValueEur.startsWith('-'))throw bad();const b=cents(v.balanceEur);if(b!==cents(v.exportValueEur)-cents(v.importCostEur)||v.direction!==(b>0n?'positive':b<0n?'negative':'balanced'))throw bad();}};
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==input.from||d.to!==input.to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||!isRecord(d.report))throw bad();
 const r=d.report;if(r.model!==input.model||r.priceBasis!=='excludingVat'||r.rounding!==(input.model==='separateEnergy'?'monthlyLineItemsHalfEven2':'billingPeriodLineItemsHalfEven2')||!Array.isArray(r.pricePeriods)||r.pricePeriods.length!==input.pricePeriods.length)throw bad();
 for(const [i,p] of r.pricePeriods.entries()){if(!isRecord(p))throw bad();for(const key of ['from','to','importPriceEurKwh','exportPriceEurKwh'] as const)if(p[key]!==input.pricePeriods[i][key])throw bad();}
 const total=coverage(r.coverage);energy(r.energy,total);valuation(r.valuation,complete(total));valuation(r.wholePeriodReference,input.model==='separateEnergy'&&complete(total));
 for(const [key,limit] of [['months',37],['seasons',13]] as const){
  const rows=r[key];if(!Array.isArray(rows)||!rows.length||rows.length>limit)throw bad();let next=input.from;const sums={expectedIntervals:0,importIntervals:0,exportIntervals:0,matchedIntervals:0,importAnnotations:0,exportAnnotations:0,invalidReadings:0};let cost=0n,revenue=0n;
  for(const row of rows){if(!isRecord(row)||typeof row.label!=='string'||!row.label.trim()||!calendarDate(row.from)||!calendarDate(row.to)||row.from!==next||row.to<row.from||row.to>input.to||typeof row.calendarPartial!=='boolean')throw bad();next=nextDate(row.to);const c=coverage(row.coverage);energy(row.energy,c);for(const field of Object.keys(sums) as (keyof typeof sums)[])sums[field]+=c[field];
   if(input.model==='periodNetting'){if(row.valuation!==null)throw bad();}else{valuation(row.valuation,complete(c));if(isRecord(row.valuation)&&row.valuation.status==='ready'){cost+=cents(String(row.valuation.importCostEur));revenue+=cents(String(row.valuation.exportValueEur));}}
  }
  if(rows.at(-1)?.to!==input.to)throw bad();for(const field of Object.keys(sums) as (keyof typeof sums)[])if(sums[field]!==total[field])throw bad();
  if(input.model==='separateEnergy'&&complete(total)&&isRecord(r.valuation)&&(cost!==cents(String(r.valuation.importCostEur))||revenue!==cents(String(r.valuation.exportValueEur))))throw bad();
 }
 if(input.model==='separateEnergy'&&complete(total)){if(!money(r.roundingDifferenceEur)||!isRecord(r.valuation)||!isRecord(r.wholePeriodReference)||cents(r.roundingDifferenceEur)!==cents(String(r.valuation.balanceEur))-cents(String(r.wholePeriodReference.balanceEur)))throw bad();}else if(r.roundingDifferenceEur!==null)throw bad();
 return d as unknown as import('#lib/types/energy.js').FinanceReport;
}

export async function getMeasurementQuality(meterId:number,from:string,to:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').QualityReport>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberite veljavno obdobje do 1096 dni.');
 const d=await request(`/api/meters/${meterId}/quality?${new URLSearchParams({from,to})}`,fetcher,signal);const bad=()=>new ApiError('Pregled kakovosti nima pričakovane oblike.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.timestampMeaning!=='intervalEnd'||d.rangeLimit!==100||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc)||!Array.isArray(d.series)||d.series.length!==3)throw bad();
 const start=Date.parse(d.startUtc),end=Date.parse(d.endUtc),step=900000,expected=(end-start)/step;
 if(!Number.isSafeInteger(expected)||expected<1)throw bad();
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const time=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 if(localDate(start)!==from||localDate(end-1)!==to||time(start)!=='00:00:00'||time(end)!=='00:00:00')throw bad();
 const roles=new Set<string>(),codes=new Set<string>();
 for(const s of d.series){
  if(!isRecord(s)||typeof s.readingType!=='string'||!s.readingType.trim()||codes.has(s.readingType)||typeof s.label!=='string'||!s.label.trim()||!['energy','power'].includes(String(s.quantity))||!['import','export'].includes(String(s.direction)))throw bad();
  const role=`${s.quantity}:${s.direction}`;if(!['energy:import','energy:export','power:import'].includes(role)||roles.has(role)||s.unit!==(s.quantity==='energy'?'kWh':'kW'))throw bad();roles.add(role);codes.add(s.readingType);
  const a=parseAnalysis(s.analysis,expected,900,s.quantity as 'energy'|'power',start,end,Number.MAX_SAFE_INTEGER);if(!a)throw bad();const c=a.coverage;
  if(!count(s.zeroIntervals)||s.zeroIntervals>c.usableIntervals)throw bad();
  for(const [key,n] of [['lastReceivedIntervalEndUtc',c.receivedIntervals],['lastUsableIntervalEndUtc',c.usableIntervals]] as const){const v=s[key];if(n===0){if(v!==null)throw bad();}else if(!isUtcTimestamp(v)||Date.parse(v)<=start||Date.parse(v)>end||(Date.parse(v)-start)%step!==0)throw bad();}
  if(typeof s.lastUsableIntervalEndUtc==='string'&&typeof s.lastReceivedIntervalEndUtc==='string'&&s.lastUsableIntervalEndUtc>s.lastReceivedIntervalEndUtc)throw bad();
  for(const key of ['missing','duplicate','invalid','annotated'] as const){const g=s[key];if(!isRecord(g)||!count(g.intervalCount)||g.intervalCount>expected||!count(g.totalRanges)||g.totalRanges>g.intervalCount||typeof g.truncated!=='boolean'||g.truncated!==(g.totalRanges>100)||!Array.isArray(g.items)||g.items.length!==Math.min(g.totalRanges,100)||(g.intervalCount===0)!==(g.totalRanges===0))throw bad();let previous=start-1,sum=0;
   for(const r of g.items){if(!isRecord(r)||!isUtcTimestamp(r.startUtc)||!isUtcTimestamp(r.endUtc)||!count(r.intervals)||r.intervals<1)throw bad();const a=Date.parse(r.startUtc),b=Date.parse(r.endUtc);if(a<start||b>end||a<=previous||b<=a||(a-start)%step!==0||(b-start)%step!==0||(b-a)/step!==r.intervals)throw bad();previous=b;sum+=r.intervals;}
   if(g.truncated?sum>g.intervalCount-(g.totalRanges-100):sum!==g.intervalCount)throw bad();
  }
  if(!isRecord(s.missing)||!isRecord(s.duplicate)||!isRecord(s.invalid)||!isRecord(s.annotated)||s.missing.intervalCount!==c.missingIntervals||s.duplicate.intervalCount!==c.duplicateIntervals||s.annotated.intervalCount!==c.annotatedIntervals||Number(s.duplicate.intervalCount)+Number(s.invalid.intervalCount)!==c.receivedIntervals-c.usableIntervals||Number(s.invalid.intervalCount)>c.invalidReadings)throw bad();
 }
 return d as unknown as import('#lib/types/energy.js').QualityReport;
}

export async function getNightReport(meterId:number,from:string,to:string,startHour=22,endHour=6,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').NightReport>{
 const hour=(n:number)=>Number.isInteger(n)&&n>=0&&n<=23;
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!hour(startHour)||!hour(endHour)||startHour===endHour)throw new ApiError('Izberite veljavno obdobje do 1096 dni in različni uri od 0 do 23.');
 const d=await request(`/api/meters/${meterId}/night?${new URLSearchParams({from,to,startHour:String(startHour),endHour:String(endHour)})}`,fetcher,signal);
 const bad=()=>new ApiError('Nočni pregled nima pričakovane oblike.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const localTime=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 const shifted=(date:string,days:number)=>new Date(Date.parse(date)+days*86400000).toISOString().slice(0,10);
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.timestampMeaning!=='intervalEnd'||d.valueBasis!=='availableNightIntervals'||d.divisionDecimalPlaces!==12||d.startHour!==startHour||d.endHour!==endHour||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc)||!isRecord(d.summary)||!Array.isArray(d.nights))throw bad();
 const start=Date.parse(d.startUtc),end=Date.parse(d.endUtc),step=900000;
 if(end<=start||localDate(start)!==from||localDate(end-1)!==to||localTime(start)!=='00:00:00'||localTime(end)!=='00:00:00')throw bad();
 const counters=['expectedIntervals','receivedIntervals','usableIntervals','missingIntervals','duplicateIntervals','invalidReadings','annotatedIntervals','coveredSeconds'] as const;
 function value(raw:unknown,expected:number):import('#lib/types/energy.js').NightValue{
  if(!isRecord(raw))throw bad();
  for(const key of counters)if(!count(raw[key]))throw bad();
  const c=raw as unknown as import('#lib/types/energy.js').NightValue;
  if(c.expectedIntervals!==expected||c.receivedIntervals>expected||c.usableIntervals>c.receivedIntervals||c.missingIntervals!==expected-c.receivedIntervals||c.duplicateIntervals>c.receivedIntervals-c.usableIntervals||c.annotatedIntervals>c.usableIntervals||c.coveredSeconds!==c.usableIntervals*900||c.receivedIntervals-c.usableIntervals-c.duplicateIntervals>c.invalidReadings)throw bad();
  if(expected===0?c.coveragePercent!==null:!decimal(c.coveragePercent)||Number(c.coveragePercent)>100||(c.usableIntervals===0&&Number(c.coveragePercent)!==0)||(c.usableIntervals===expected&&Number(c.coveragePercent)!==100))throw bad();
  if(c.usableIntervals===0?c.energyKwh!==null||c.averagePowerKw!==null:!decimal(c.energyKwh)||!decimal(c.averagePowerKw))throw bad();
  return c;
 }
 const sums=()=>Object.fromEntries(counters.map(key=>[key,0])) as Record<typeof counters[number],number>;
 const totals={import:sums(),export:sums()};let whole=0,partial=0,nonexistent=0,eligible=0,annotations=0,previousEnd=start;
 const wraps=startHour>endHour,first=wraps&&endHour>0?shifted(from,-1):from;
 if(d.nights.length!==(Date.parse(to)-Date.parse(first))/86400000+1)throw bad();
 for(const [index,n] of d.nights.entries()){
  if(!isRecord(n)||n.date!==shifted(first,index)||!isUtcTimestamp(n.fullStartUtc)||!isUtcTimestamp(n.fullEndUtc)||!isUtcTimestamp(n.startUtc)||!isUtcTimestamp(n.endUtc)||!count(n.expectedFullIntervals)||typeof n.calendarPartial!=='boolean')throw bad();
  const fs=Date.parse(n.fullStartUtc),fe=Date.parse(n.fullEndUtc),a=Date.parse(n.startUtc),b=Date.parse(n.endUtc),expected=(b-a)/step;
  if(fe<fs||fe-fs>25*3600000||a!==Math.max(start,fs)||b!==Math.min(end,fe)||a<previousEnd||b<a||!Number.isSafeInteger(expected)||n.expectedFullIntervals!==(fe-fs)/step||localDate(fs)!==n.date||localDate(fe)!==(wraps?shifted(String(n.date),1):n.date)||n.calendarPartial!==(a!==fs||b!==fe))throw bad();
  previousEnd=b;
  for(const direction of ['import','export'] as const){const v=value(n[direction],expected);for(const key of counters)totals[direction][key]+=v[key];}
  const imported=n.import as import('#lib/types/energy.js').NightValue;
  const canEstimate=!n.calendarPartial&&expected>=12&&imported.usableIntervals===expected&&imported.invalidReadings===0;
  if(canEstimate){if(!decimal(n.lowerDecileImportPowerKw))throw bad();eligible++;annotations+=imported.annotatedIntervals;}
  else if(n.lowerDecileImportPowerKw!==null)throw bad();
  if(n.calendarPartial)partial++;else if(n.expectedFullIntervals>0)whole++;if(n.expectedFullIntervals===0)nonexistent++;
 }
 const s=d.summary;
 for(const direction of ['import','export'] as const){const v=value(s[direction],totals[direction].expectedIntervals);for(const key of counters)if(v[key]!==totals[direction][key])throw bad();}
 if(s.wholeNights!==whole||s.partialNights!==partial||s.nonexistentWindows!==nonexistent||!isRecord(s.baseline))throw bad();
 const b=s.baseline;
 if(b.method!=='medianNightP10NearestRank'||b.minimumNights!==3||b.minimumIntervalsPerNight!==12||b.eligibleNights!==eligible||b.annotatedIntervals!==annotations||(eligible>=3?b.unavailableReason!==null||!decimal(b.estimateKw):b.estimateKw!==null||b.unavailableReason!=='insufficientCompleteNights'))throw bad();
 return d as unknown as import('#lib/types/energy.js').NightReport;
}

export async function getPatternReport(meterId:number,from:string,to:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').PatternReport>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>31)throw new ApiError('Za primerjavo s preteklimi meritvami izberite obdobje do 31 dni.');
 const d=await request(`/api/meters/${meterId}/patterns?${new URLSearchParams({from,to})}`,fetcher,signal),bad=()=>new ApiError('Primerjava s preteklostjo nima pričakovane oblike.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const signed=(v:unknown):v is string=>typeof v==='string'&&/^-?\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const zero=(v:unknown)=>typeof v==='string'&&/^0+(?:\.0+)?$/.test(v);
 const shifted=(date:string,n:number)=>new Date(Date.parse(date)+n*86400000).toISOString().slice(0,10);
 const weekday=(date:string)=>(new Date(`${date}T12:00:00Z`).getUTCDay()+6)%7+1;
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.timestampMeaning!=='intervalEnd'||d.method!=='sameWeekdayHourMedianIqrV1'||d.valueBasis!=='completeLocalHours'||d.divisionDecimalPlaces!==12||d.lookbackDays!==56||d.minimumReferenceDays!==4||d.fenceMultiplier!=='1.5'||d.minimumAbsoluteDeviationKw!=='0.25'||d.minimumRelativeDeviationPercent!=='25'||d.persistentMinimumDays!==3||d.persistentMinimumHoursPerDay!==3||d.referenceFrom!==shifted(from,-56)||d.referenceTo!==shifted(from,-1)||!Array.isArray(d.referenceProfiles)||d.referenceProfiles.length!==7||!Array.isArray(d.days)||d.days.length!==(Date.parse(to)-Date.parse(from))/86400000+1||!isRecord(d.summary)||!Array.isArray(d.groups)||d.groups.length!==2)throw bad();
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const time=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 for(const field of ['startUtc','endUtc','referenceStartUtc','referenceEndUtc'])if(!isUtcTimestamp(d[field])||time(Date.parse(String(d[field])))!=='00:00:00')throw bad();
 const start=Date.parse(String(d.startUtc)),end=Date.parse(String(d.endUtc));if(localDate(start)!==from||localDate(end-1)!==to||localDate(Date.parse(String(d.referenceStartUtc)))!==d.referenceFrom||d.referenceEndUtc!==d.startUtc)throw bad();
 const referenceKeys=['medianPowerKw','lowerQuartileKw','upperQuartileKw','lowerFenceKw','upperFenceKw','minimumDeviationKw'] as const;
 for(const [w,profile] of d.referenceProfiles.entries()){
  if(!isRecord(profile)||profile.weekday!==w+1||!Array.isArray(profile.hours)||profile.hours.length!==24)throw bad();
  for(const [h,hour] of profile.hours.entries()){
   if(!isRecord(hour)||hour.hour!==h)throw bad();
   for(const direction of ['import','export'] as const){const r=hour[direction];if(!isRecord(r)||!count(r.sampleDays)||r.sampleDays>8||!count(r.annotatedIntervals)||r.annotatedIntervals>r.sampleDays*8||!Array.isArray(r.dates)||r.dates.length!==r.sampleDays)throw bad();let previous='';
    for(const date of r.dates){if(!calendarDate(date)||date<=previous||date<String(d.referenceFrom)||date>String(d.referenceTo)||weekday(date)!==w+1)throw bad();previous=date;}
    for(const key of referenceKeys)if(r.sampleDays>=4?!decimal(r[key]):r[key]!==null)throw bad();
    if(r.sampleDays>=4&&(Number(r.lowerFenceKw)>Number(r.lowerQuartileKw)||Number(r.lowerQuartileKw)>Number(r.medianPowerKw)||Number(r.medianPowerKw)>Number(r.upperQuartileKw)||Number(r.upperQuartileKw)>Number(r.upperFenceKw)||Number(r.minimumDeviationKw)<0.25))throw bad();
   }
  }
 }
 const totals=()=>({comparableHours:0,aboveHours:0,belowHours:0,incompleteHours:0,insufficientHistoryHours:0,nonexistentHours:0});
 const summary={import:totals(),export:totals()};
 const counters=['expectedIntervals','usableIntervals','annotatedIntervals','invalidReadings'] as const;
 function value(v:unknown,expected:number,day:boolean):import('#lib/types/energy.js').PatternValue{
  if(!isRecord(v))throw bad();for(const key of counters)if(!count(v[key]))throw bad();
  if(v.expectedIntervals!==expected||Number(v.usableIntervals)>expected||Number(v.annotatedIntervals)>Number(v.usableIntervals)||!count(v.referenceSampleDays)||v.referenceSampleDays>8)throw bad();
  if(v.usableIntervals===0?v.energyKwh!==null||v.averagePowerKw!==null:!decimal(v.energyKwh)||!decimal(v.averagePowerKw))throw bad();
  if(expected===0?v.referenceEnergyKwh!==null||v.referencePowerKw!==null:v.referenceSampleDays>=4?!decimal(v.referenceEnergyKwh)||!decimal(v.referencePowerKw):v.referenceEnergyKwh!==null||v.referencePowerKw!==null)throw bad();
  const complete=expected>0&&v.usableIntervals===expected&&v.invalidReadings===0;
  const state=expected===0?'nonexistentHour':!complete?'incompleteCurrent':v.referenceSampleDays<4?'insufficientHistory':day?'compared':null;
  if(state!==null?v.status!==state:!['above','below','withinRange'].includes(String(v.status)))throw bad();
  const compared=['above','below','withinRange','compared'].includes(String(v.status));
  if(compared){if(!signed(v.differenceKwh)||!signed(v.differencePowerKw))throw bad();if(zero(v.referenceEnergyKwh)?v.percentChange!==null||v.percentUnavailableReason!=='zeroBaseline':!signed(v.percentChange)||v.percentUnavailableReason!==null)throw bad();}
  else if([v.differenceKwh,v.differencePowerKw,v.percentChange,v.percentUnavailableReason].some(x=>x!==null))throw bad();
  return v as unknown as import('#lib/types/energy.js').PatternValue;
 }
 for(const [i,raw] of d.days.entries()){
  if(!isRecord(raw)||raw.date!==shifted(from,i)||raw.weekday!==weekday(String(raw.date))||!Array.isArray(raw.hours)||raw.hours.length!==24)throw bad();
  const sums={import:{expectedIntervals:0,usableIntervals:0,annotatedIntervals:0,invalidReadings:0},export:{expectedIntervals:0,usableIntervals:0,annotatedIntervals:0,invalidReadings:0}};
  const samples={import:8,export:8};
  for(const [h,hour] of raw.hours.entries()){
   if(!isRecord(hour)||hour.hour!==h||!isRecord(hour.import)||![0,4,8].includes(Number(hour.import.expectedIntervals)))throw bad();
   const expected=Number(hour.import.expectedIntervals);
   for(const direction of ['import','export'] as const){const v=value(hour[direction],expected,false);const profile=d.referenceProfiles[Number(raw.weekday)-1];if(!isRecord(profile)||!Array.isArray(profile.hours)||!isRecord(profile.hours[h])||!isRecord(profile.hours[h][direction])||v.referenceSampleDays!==profile.hours[h][direction].sampleDays)throw bad();if(expected>0)samples[direction]=Math.min(samples[direction],v.referenceSampleDays);for(const key of counters)sums[direction][key]+=v[key];const c=summary[direction];switch(v.status){case 'above':c.aboveHours++;c.comparableHours++;break;case 'below':c.belowHours++;c.comparableHours++;break;case 'withinRange':c.comparableHours++;break;case 'incompleteCurrent':c.incompleteHours++;break;case 'insufficientHistory':c.insufficientHistoryHours++;break;default:c.nonexistentHours++;}}
  }
  if(![92,96,100].includes(sums.import.expectedIntervals))throw bad();
  for(const direction of ['import','export'] as const){const v=value(raw[direction],sums[direction].expectedIntervals,true);for(const key of counters)if(v[key]!==sums[direction][key])throw bad();if(v.referenceSampleDays!==samples[direction])throw bad();}
 }
 for(const direction of ['import','export'] as const){const s=d.summary[direction];if(!isRecord(s))throw bad();for(const key of Object.keys(summary[direction]) as (keyof typeof summary.import)[])if(s[key]!==summary[direction][key])throw bad();const runs=d.summary[direction==='import'?'importRuns':'exportRuns'];if(!Array.isArray(runs)||runs.length>10)throw bad();let previous='';for(const r of runs){if(!isRecord(r)||!calendarDate(r.from)||!calendarDate(r.to)||r.from<from||r.to>to||r.from<=previous||r.to<r.from||!['above','below'].includes(String(r.direction))||r.days!==(Date.parse(r.to)-Date.parse(r.from))/86400000+1||Number(r.days)<3||!count(r.affectedHours)||r.affectedHours<Number(r.days)*3||r.affectedHours>Number(r.days)*24)throw bad();previous=r.to;}}
 for(const [i,g] of d.groups.entries()){if(!isRecord(g)||g.kind!==(i===0?'weekday':'weekend'))throw bad();const days=d.days.filter(v=>isRecord(v)&&Number(v.weekday)>=(i===0?1:6)&&Number(v.weekday)<=(i===0?5:7));if(g.selectedDays!==days.length)throw bad();for(const direction of ['import','export'] as const){const v=g[direction];if(!isRecord(v)||!count(v.completeDays)||!count(v.comparableDays)||v.comparableDays>v.completeDays||v.completeDays>days.length)throw bad();if(v.comparableDays===0?v.averageMeasuredKwhPerDay!==null||v.averageReferenceKwhPerDay!==null:!decimal(v.averageMeasuredKwhPerDay)||!decimal(v.averageReferenceKwhPerDay))throw bad();}}
 return d as unknown as import('#lib/types/energy.js').PatternReport;
}

export async function getInsights(meterId:number,from:string,to:string,thresholdKw='5',startHour=22,endHour=6,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').InsightsReport>{
 const hour=(n:number)=>Number.isInteger(n)&&n>=0&&n<=23;
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>31||!/^\d{1,22}(?:\.\d{1,20})?$/.test(thresholdKw)||!hour(startHour)||!hour(endHour)||startHour===endHour)throw new ApiError('Izberite obdobje do 31 dni, različni uri nočnega okna in nenegativen prag.');
 const d=await request(`/api/meters/${meterId}/insights?${new URLSearchParams({from,to,thresholdKw,startHour:String(startHour),endHour:String(endHour)})}`,fetcher,signal);
 const bad=()=>new ApiError('Ugotovitve nimajo pričakovane podatkovne podlage.');
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const normal=(v:string)=>{const [w,f='']=v.split('.'),tail=f.replace(/0+$/,'');return (w.replace(/^0+(?=\d)/,'')||'0')+(tail?'.'+tail:'');};
 const shift=(date:string,n:number)=>new Date(Date.parse(date)+n*86400000).toISOString().slice(0,10);
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.timestampMeaning!=='intervalEnd'||d.method!=='evidenceRulesV1'||d.startHour!==startHour||d.endHour!==endHour||!decimal(d.thresholdKw)||normal(d.thresholdKw)!==normal(thresholdKw)||d.referenceFrom!==shift(from,-56)||d.referenceTo!==shift(from,-1)||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc)||!Array.isArray(d.series)||d.series.length!==2||!Array.isArray(d.findings)||d.findings.length<2||d.findings.length>9)throw bad();
 const a=Date.parse(d.startUtc),b=Date.parse(d.endUtc),expected=(b-a)/900000;
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const time=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 if(!Number.isSafeInteger(expected)||expected<1||localDate(a)!==from||localDate(b-1)!==to||time(a)!=='00:00:00'||time(b)!=='00:00:00')throw bad();
 const clockHour=new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit',hour:'2-digit',hourCycle:'h23'});
 const slots=new Set<string>();for(let t=a;t<b;t+=3600000)slots.add(clockHour.format(t));
 const analyses=d.series.map((s,i)=>{if(!isRecord(s)||s.direction!==(i===0?'import':'export'))throw bad();const v=parseAnalysis(s.analysis,expected,900,'energy',a,b,Number.MAX_SAFE_INTEGER);if(!v)throw bad();return v;});
 const ids=new Set<string>();let lastPriority=-1;
 for(const f of d.findings){
  if(!isRecord(f)||typeof f.kind!=='string'||!Object.hasOwn(insightDefinitions,f.kind)||!['import','export'].includes(String(f.direction))||f.id!==`${f.kind}:${f.direction}`||ids.has(String(f.id)))throw bad();ids.add(String(f.id));
  const kind=f.kind as keyof typeof insightDefinitions,def=insightDefinitions[kind];
  if(f.source!==def.source||f.priority!==def.priority||!Array.isArray(f.evidence)||f.evidence.length!==def.keys.length)throw bad();
  const priority=['data','review','information'].indexOf(def.priority);if(priority<lastPriority)throw bad();lastPriority=priority;
  const values:Record<string,string>={};
  for(const [i,v] of f.evidence.entries()){
   if(!isRecord(v)||v.key!==def.keys[i]||!decimal(v.value))throw bad();values[String(v.key)]=v.value;
   if(!['thresholdKw','aboveDurationHours','abovePercent','aboveEnergyKwh','longestHours','maximumPowerKw','baselineKw'].includes(String(v.key))&&(!/^\d+$/.test(v.value)||!Number.isSafeInteger(Number(v.value))))throw bad();
  }
  const v=(key:string)=>Number(values[key]);const analysis=analyses[f.direction==='import'?0:1],c=analysis.coverage;
  if(f.focus!==null){if(!isRecord(f.focus)||!isUtcTimestamp(f.focus.startUtc)||!isUtcTimestamp(f.focus.endUtc))throw bad();const s=Date.parse(f.focus.startUtc),e=Date.parse(f.focus.endUtc);if(s<a||e>b||e<=s||(s-a)%900000!==0||(e-a)%900000!==0)throw bad();}
  if(kind==='noData'||kind==='incompleteData'){
   if(v('missingIntervals')!==c.missingIntervals||v('duplicateIntervals')!==c.duplicateIntervals||v('invalidReadings')!==c.invalidReadings||f.focus!==null||(kind==='noData'?c.usableIntervals!==0:c.status!=='partial'))throw bad();
  }else if(c.usableIntervals===0)throw bad();
  if(kind==='qualityAnnotations'&&(v('annotatedIntervals')!==c.annotatedIntervals||c.annotatedIntervals===0||f.focus!==null))throw bad();
  if(f.source==='patterns'){
   if(v('aboveHours')+v('belowHours')>v('comparableHours')||v('comparableHours')+v('insufficientHistoryHours')+v('incompleteHours')!==slots.size)throw bad();
   if(kind==='historyUnavailable'&&v('comparableHours')!==0||kind==='historicalWithinRange'&&(v('comparableHours')===0||v('aboveHours')+v('belowHours')!==0)||kind==='historicalDeviation'&&v('aboveHours')+v('belowHours')===0)throw bad();
   if(kind==='persistentAbove'||kind==='persistentBelow'){if(f.focus===null||v('runDays')<3||v('affectedHours')<v('runDays')*3||v('affectedHours')>v('runDays')*24||v('affectedHours')>v(kind==='persistentAbove'?'aboveHours':'belowHours'))throw bad();const focus=f.focus as Record<string,unknown>,s=Date.parse(String(focus.startUtc)),e=Date.parse(String(focus.endUtc));if(time(s)!=='00:00:00'||time(e)!=='00:00:00'||(Date.parse(localDate(e-1))-Date.parse(localDate(s)))/86400000+1!==v('runDays'))throw bad();}else if(f.focus!==null)throw bad();
  }
  if(f.source==='night'&&(f.direction!=='import'||v('eligibleNights')>(Date.parse(to)-Date.parse(from))/86400000+1||v('minimumNights')!==3||f.focus!==null||(kind==='nightBaseline'?v('eligibleNights')<3:v('eligibleNights')>=3)))throw bad();
  if(f.source==='load'){
   if(normal(values.thresholdKw)!==normal(thresholdKw)||f.focus===null)throw bad();
   if(kind==='thresholdDuration'){if(v('aboveIntervals')<1||v('aboveIntervals')>c.usableIntervals||v('aboveDurationHours')!==v('aboveIntervals')/4||Math.abs(v('abovePercent')-v('aboveIntervals')*100/c.usableIntervals)>1e-10||v('aboveEnergyKwh')<=0||v('runCount')<1||v('runCount')>v('aboveIntervals')||v('longestHours')<0.25||v('longestHours')>v('aboveDurationHours')||(Date.parse(String((f.focus as Record<string,unknown>).endUtc))-Date.parse(String((f.focus as Record<string,unknown>).startUtc)))/3600000!==v('longestHours'))throw bad();}
   else if(values.maximumPowerKw!==analysis.available.maximumPowerKw||v('maximumOccurrences')<1||v('maximumOccurrences')>c.usableIntervals||(Date.parse(String((f.focus as Record<string,unknown>).endUtc))-Date.parse(String((f.focus as Record<string,unknown>).startUtc)))!==900000||(f.focus as Record<string,unknown>).endUtc!==analysis.available.peakIntervalEndUtc||kind==='zeroMeasurements'&&v('maximumPowerKw')!==0||kind==='measuredMaximum'&&v('maximumPowerKw')<=0)throw bad();
  }
 }
 for(const [i,direction] of ['import','export'].entries()){
  const selected=d.findings.filter(f=>isRecord(f)&&f.direction===direction) as Record<string,unknown>[];
  const kinds=selected.map(f=>String(f.kind));const c=analyses[i].coverage;
  if(c.usableIntervals===0?(kinds.length!==1||kinds[0]!=='noData'):(kinds.includes('noData')||kinds.includes('incompleteData')!==(c.status==='partial')||kinds.includes('qualityAnnotations')!==(c.annotatedIntervals>0)||selected.filter(f=>f.source==='patterns').length!==1||selected.filter(f=>f.source==='load').length!==1||selected.filter(f=>f.source==='night').length!==(i===0?1:0)))throw bad();
 }
 return d as unknown as import('#lib/types/energy.js').InsightsReport;
}

export async function getEnergyReport(meterId:number,from:string,to:string,grouping:'month'|'year'='month',fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').SignedReport>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!['month','year'].includes(grouping))throw new ApiError('Izberite veljavno obdobje do 1096 dni in združevanje po mesecih ali letih.');
 const d=await request(`/api/meters/${meterId}/report?${new URLSearchParams({from,to,grouping})}`,fetcher,signal);
 return parseEnergyReport(d,meterId,from,to,grouping);
}
function parseEnergyReport(d:unknown,meterId:number,from:string,to:string,grouping:'month'|'year') {
 const bad=()=>new ApiError('Poročilo nima pričakovane oblike ali pokritosti.');
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const signed=(v:unknown)=>typeof v==='string'&&/^-?\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 if(!isRecord(d)||typeof d.signature!=='string'||!/^[a-f\d]{64}$/.test(d.signature)||!isRecord(d.report))throw bad();
 const r=d.report;if(!isRecord(r.meter)||r.meter.id!==meterId||typeof r.meter.name!=='string'||!r.meter.name.trim()||r.from!==from||r.to!==to||r.grouping!==grouping||r.timezone!=='Europe/Ljubljana'||r.intervalMinutes!==15||r.timestampMeaning!=='intervalEnd'||r.method!=='energyReportV1'||!isUtcTimestamp(r.startUtc)||!isUtcTimestamp(r.endUtc)||!isUtcTimestamp(r.generatedAtUtc)||!isUtcTimestamp(r.expiresAtUtc)||Date.parse(r.expiresAtUtc)-Date.parse(r.generatedAtUtc)!==1800000||!Array.isArray(r.rows)||!r.rows.length||r.rows.length>(grouping==='month'?37:4))throw bad();
 const localDate=(n:number)=>new Intl.DateTimeFormat('sv-SE',{timeZone:'Europe/Ljubljana',year:'numeric',month:'2-digit',day:'2-digit'}).format(n);
 const clock=(n:number)=>new Intl.DateTimeFormat('en-GB',{timeZone:'Europe/Ljubljana',hour:'2-digit',minute:'2-digit',second:'2-digit',hourCycle:'h23'}).format(n);
 const a=Date.parse(r.startUtc),b=Date.parse(r.endUtc);if(b<=a||localDate(a)!==from||localDate(b-1)!==to||clock(a)!=='00:00:00'||clock(b)!=='00:00:00')throw bad();
 const summary=(v:unknown,start:number,end:number)=>{
  const expected=(end-start)/900000;if(!Number.isSafeInteger(expected)||expected<1||!isRecord(v)||!count(v.matchedIntervals)||v.matchedIntervals>expected)throw bad();
  for(const direction of ['import','export']){
   const s=v[direction];if(!isRecord(s))throw bad();for(const key of ['expectedIntervals','receivedIntervals','usableIntervals','missingIntervals','duplicateIntervals','invalidReadings','annotatedIntervals'])if(!count(s[key]))throw bad();
   if(s.expectedIntervals!==expected||Number(s.receivedIntervals)>expected||Number(s.usableIntervals)>Number(s.receivedIntervals)||s.missingIntervals!==expected-Number(s.receivedIntervals)||Number(s.duplicateIntervals)>Number(s.receivedIntervals)||Number(s.annotatedIntervals)>Number(s.usableIntervals)||s.complete!==(s.usableIntervals===expected&&s.invalidReadings===0)||!decimal(s.coveragePercent)||Math.abs(Number(s.coveragePercent)-Number(s.usableIntervals)*100/expected)>1e-10||Number(v.matchedIntervals)>Number(s.usableIntervals))throw bad();
   if(s.usableIntervals===0){if([s.energyKwh,s.averagePowerKw,s.maximumPowerKw,s.peakIntervalEndUtc].some(x=>x!==null))throw bad();}
   else if(!decimal(s.energyKwh)||!decimal(s.averagePowerKw)||!decimal(s.maximumPowerKw)||!isUtcTimestamp(s.peakIntervalEndUtc)||Date.parse(s.peakIntervalEndUtc)<=start||Date.parse(s.peakIntervalEndUtc)>end||(Date.parse(s.peakIntervalEndUtc)-start)%900000!==0)throw bad();
  }
  const i=v.import as Record<string,unknown>,e=v.export as Record<string,unknown>;if(i.complete&&e.complete&&v.matchedIntervals===expected?!signed(v.netImportKwh):v.netImportKwh!==null)throw bad();
 };
 summary(r.summary,a,b);let next=from,previous=a;
 for(const row of r.rows){
  if(!isRecord(row)||row.from!==next||!calendarDate(row.to)||!isUtcTimestamp(row.startUtc)||!isUtcTimestamp(row.endUtc))throw bad();
  const endDate=grouping==='year'?`${next.slice(0,4)}-12-31`:new Date(Date.UTC(Number(next.slice(0,4)),Number(next.slice(5,7)),0)).toISOString().slice(0,10),last=endDate>to?to:endDate;
  const start=Date.parse(row.startUtc),end=Date.parse(row.endUtc);
  if(row.to!==last||row.label!==next.slice(0,grouping==='year'?4:7)||row.calendarPartial!==(next!==(grouping==='year'?`${next.slice(0,4)}-01-01`:`${next.slice(0,7)}-01`)||last!==endDate)||start!==previous||end<=start||end>b||localDate(start)!==next||localDate(end-1)!==last||clock(start)!=='00:00:00'||clock(end)!=='00:00:00')throw bad();
  summary(row.summary,start,end);previous=end;next=new Date(Date.parse(last)+86400000).toISOString().slice(0,10);
 }
 if(r.edition!==undefined){const e=r.edition;if(!isRecord(e)||!['lite','pro'].includes(String(e.profile))||typeof e.bundleId!=='string'||!/^[a-f\d]{64}$/.test(e.bundleId)||!calendarDate(e.analysisFrom)||!calendarDate(e.analysisTo)||e.analysisFrom<from||e.analysisTo>to||e.analysisTo<e.analysisFrom||(Date.parse(e.analysisTo)-Date.parse(e.analysisFrom))/86400000>=31||!calendarDate(e.detailDate)||e.detailDate<e.analysisFrom||e.detailDate>e.analysisTo||!Array.isArray(e.settings)||!e.settings.every(v=>typeof v==='string')||!Array.isArray(e.sections)||!e.sections.length||!e.sections.every(v=>isRecord(v)&&typeof v.title==='string'&&v.title.length>0&&count(v.charts)&&count(v.tables)))throw bad();}
 if(previous!==b)throw bad();return d as unknown as import('#lib/types/energy.js').SignedReport;
}
export type ReportFormat='csv'|'xlsx'|'pdf';
async function downloadResponse(path:string,fetcher:Fetcher,signal:AbortSignal|undefined,payload?:Record<string,unknown>):Promise<Blob>{
 const timeout=AbortSignal.timeout(65000);let response:Response;
 try{response=await fetcher(path,{method:payload?'POST':'GET',headers:{Accept:'*/*',...(payload?{'Content-Type':'application/json'}:{})},...(payload?{body:JSON.stringify(payload)}:{}),signal:signal?AbortSignal.any([signal,timeout]):timeout,cache:'no-store'});}catch(e){if(signal?.aborted)throw e;throw new ApiError(timeout.aborted?'Priprava prenosa je trajala predolgo.':'Datoteke ni bilo mogoče prenesti.');}
 if(!response.ok){let message=`Prenos ni uspel (HTTP ${response.status}).`;try{const data=await response.json();if(isRecord(data)&&typeof data.error==='string')message=data.error;}catch{}throw new ApiError(message,response.status);}
 const data=await response.arrayBuffer();if(data.byteLength>16*1024*1024)throw new ApiError('Datoteka je prevelika. Izberite krajše obdobje.');return new Blob([data],{type:response.headers.get('content-type')??'application/octet-stream'});
}
export async function exportEnergyReport(snapshot:import('#lib/types/energy.js').SignedReport,format:ReportFormat,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<Blob>{
 if(!['csv','xlsx','pdf'].includes(format)||!Number.isInteger(snapshot.report.meter.id)||snapshot.report.meter.id<1)throw new ApiError('Vrsta prenosa ni veljavna.');
 return downloadResponse(`/api/meters/${snapshot.report.meter.id}/report-export`,fetcher,signal,{snapshot,format});
}
export async function exportIntervalCsv(meterId:number,from:string,to:string,series:'import'|'export'|'power'|'energy'|'all'='energy',fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<Blob>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>31||!['import','export','power','energy','all'].includes(series))throw new ApiError('Za posamezne meritve izberite obdobje do 31 dni in vrsto podatkov.');
 return downloadResponse(`/api/meters/${meterId}/interval-export?${new URLSearchParams({from,to,series})}`,fetcher,signal);
}

export async function prepareEnergyReport(meterId:number,input:import('#lib/types/energy.js').ReportPreparation,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').SignedReport>{
 const {from,to,grouping,analysisFrom,analysisTo,detailDate}=input;
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000>=1096||!['month','year'].includes(grouping)||!['lite','pro'].includes(input.profile)||!calendarDate(analysisFrom)||!calendarDate(analysisTo)||analysisFrom<from||analysisTo>to||analysisTo<analysisFrom||(Date.parse(analysisTo)-Date.parse(analysisFrom))/86400000>=31||!calendarDate(detailDate)||detailDate<analysisFrom||detailDate>analysisTo||!/^\d{1,22}(?:\.\d{1,20})?$/.test(input.thresholdKw)||![input.startHour,input.endHour].every(h=>Number.isInteger(h)&&h>=0&&h<=23)||input.startHour===input.endHour)throw new ApiError('Preverite obdobje poročila, največ 31 dni podrobnih analiz, izbrani dan, prag in nočno okno.');
 if(Boolean(input.comparisonFrom)!==Boolean(input.comparisonTo)||input.profile==='lite'&&(input.finance||input.comparisonFrom||input.comparisonTo||input.seasonComparison))throw new ApiError('Primerjava in potrjeni cenik sodita v poročilo Pro.');
 if(input.comparisonFrom&&input.comparisonTo&&(!calendarDate(input.comparisonFrom)||!calendarDate(input.comparisonTo)||input.comparisonTo<input.comparisonFrom||(Date.parse(input.comparisonTo)-Date.parse(input.comparisonFrom))/86400000>=1096))throw new ApiError('Primerjalno obdobje ni veljavno.');
 if(input.finance&&(input.finance.from!==from||input.finance.to!==to||!input.finance.pricesConfirmed))throw new ApiError('Cenik mora biti potrjen za isto obdobje kot poročilo.');
 if(input.seasonComparison&&(!['winter','spring','summer','autumn'].includes(input.seasonComparison.kind)||![input.seasonComparison.currentYear,input.seasonComparison.previousYear].every(y=>Number.isInteger(y)&&y>=1001&&y<=9999)||input.seasonComparison.currentYear===input.seasonComparison.previousYear))throw new ApiError('Preverite leti in koledarski letni čas za primerjavo.');
 const data=await request(`/api/meters/${meterId}/report-prepare`,fetcher,signal,input as unknown as Record<string,unknown>,125000);
 const snapshot=parseEnergyReport(data,meterId,from,to,grouping),edition=snapshot.report.edition;
 if(!edition||edition.profile!==input.profile||edition.analysisFrom!==analysisFrom||edition.analysisTo!==analysisTo||edition.detailDate!==detailDate)throw new ApiError('Poročilo ne ustreza izbranemu pogledu ali obdobju analiz.');
 return snapshot;
}
