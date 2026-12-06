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

async function request(path: string, fetcher: Fetcher, signal?: AbortSignal, payload?: Record<string,unknown>): Promise<unknown> {
	const timeout = AbortSignal.timeout(8_000);
	const requestSignal = signal ? AbortSignal.any([signal, timeout]) : timeout;

	try {
		const response = await fetcher(path, {
			headers: { Accept: 'application/json', ...(payload===undefined?{}:{'Content-Type':'application/json'}) },
			...(payload===undefined?{}:{method:'POST',body:JSON.stringify(payload)}),
			signal: requestSignal,
			cache: 'no-store'
		});

		if (!response.ok) {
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
		if (timeout.aborted) throw new ApiError('Backend se ni odzval v osmih sekundah.');
		throw new ApiError('Povezava z backendom ni na voljo. Preveri, ali strežnik deluje.');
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
			throw new ApiError('Merilno mesto mora vsebovati številčni id in neprazno ime name.');
		}
		if (ids.has(item.id)) throw new ApiError('Backend je vrnil podvojene identifikatorje merilnih mest.');
		ids.add(item.id);
		return { id: item.id, name: item.name };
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

function parseBalance(value: unknown, expected: number): EnergyBalance | null {
	if (value === undefined || value === null) return null;
	const bad = () => new ApiError('Energetska razlika nima pričakovane oblike.');
	if (!isRecord(value) || value.valueBasis !== 'matchedIntervals' || value.expectedIntervals !== expected
		|| typeof value.matchedIntervals !== 'number' || !Number.isInteger(value.matchedIntervals) || value.matchedIntervals < 0 || value.matchedIntervals > expected
		|| value.complete !== (value.matchedIntervals === expected) || typeof value.annotatedIntervals !== 'number' || !Number.isInteger(value.annotatedIntervals)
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
		throw new ApiError('Izberi veljavno merilno mesto in datum.');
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
			if (timestamp <= start || timestamp > end || timestamp <= previous || (timestamp - start) % (Number(data.intervalMinutes) * 60_000) !== 0) throw invalid();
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
		intervalMinutes: Number(data.intervalMinutes), timestampMeaning: 'intervalEnd', startUtc: data.startUtc, endUtc: data.endUtc, series, energyBalance: parseBalance(data.energyBalance, (end-start)/(Number(data.intervalMinutes)*60_000)) };
}


function calendarDate(value:unknown):value is string {
	return typeof value==='string' && /^\d{4}-\d{2}-\d{2}$/.test(value) && value>='1000-01-01' && value<='9999-12-30'
		&& Number.isFinite(Date.parse(`${value}T00:00:00Z`)) && new Date(`${value}T00:00:00Z`).toISOString().slice(0,10)===value;
}
export async function getMeterAvailability(meterId:number,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<MeterAvailability>{
	if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295)throw new ApiError('Izberi veljavno merilno mesto.');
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
		const energyBalance=parseBalance(value.energyBalance,(end-start)/900000);if(!energyBalance)throw bad();
		return {series,energyBalance};
}

export async function getPeriodAnalytics(meterId:number,from:string,to:string,resolution:AnalyticsResolution='day',fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<PeriodAnalytics>{
	if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||!['hour','day','month'].includes(resolution)||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberi veljavno obdobje do 1096 dni in časovno skupino.');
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
    if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||!calendarDate(previousFrom)||!calendarDate(previousTo)||to<from||previousTo<previousFrom||[ [from,to],[previousFrom,previousTo] ].some(([a,b])=>(Date.parse(b)-Date.parse(a))/86400000+1>1096))throw new ApiError('Izberi dve veljavni obdobji do 1096 dni.');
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
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberi veljavno obdobje do 1096 dni.');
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
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!/^\d{1,22}(?:\.\d{1,20})?$/.test(thresholdKw))throw new ApiError('Izberi veljavno obdobje in nenegativen prag v kW.');
 const d=await request(`/api/meters/${meterId}/duration?${new URLSearchParams({from,to,thresholdKw})}`,fetcher,signal);
 const bad=()=>new ApiError('Krivulja trajanja nima pričakovane oblike.');
 const decimal=(v:unknown):v is string=>typeof v==='string'&&/^\d+(?:\.\d+)?$/.test(v)&&Number.isFinite(Number(v));
 const count=(v:unknown):v is number=>typeof v==='number'&&Number.isSafeInteger(v)&&v>=0;
 const normalized=(v:string)=>{const [w,f='']=v.split('.');const fraction=f.replace(/0+$/,'');return (w.replace(/^0+(?=\d)/,'')||'0')+(fraction?'.'+fraction:'');};
 if(!isRecord(d)||!isRecord(d.meter)||d.meter.id!==meterId||typeof d.meter.name!=='string'||!d.meter.name.trim()||d.from!==from||d.to!==to||d.timezone!=='Europe/Ljubljana'||d.intervalMinutes!==15||d.valueBasis!=='usableIntervals'||!isUtcTimestamp(d.startUtc)||!isUtcTimestamp(d.endUtc)||!Array.isArray(d.series)||d.series.length!==2)throw bad();
 const start=Date.parse(d.startUtc),end=Date.parse(d.endUtc),expected=(end-start)/900000;
 if(!Number.isInteger(expected)||expected<1)throw bad();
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
 }
 return d as unknown as import('#lib/types/energy.js').DurationCurve;
}

export async function getSeasonalAnalytics(meterId:number,from:string,to:string,fetcher:Fetcher=fetch,signal?:AbortSignal):Promise<import('#lib/types/energy.js').SeasonalAnalytics>{
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberi veljavno sezonsko obdobje do 1096 dni.');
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
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!rate(importPrice)||!rate(exportPrice)||!confirmed)throw new ApiError('Vnesi obe enotni ceni brez DDV in potrdi veljavnost za celotno obdobje.');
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
 const badInput=()=>new ApiError('Preveri model, potrditve in cenovna obdobja. Cenik mora brez vrzeli pokriti izbrano obdobje.');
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
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096)throw new ApiError('Izberi veljavno obdobje do 1096 dni.');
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
 if(!Number.isInteger(meterId)||meterId<1||meterId>4294967295||!calendarDate(from)||!calendarDate(to)||to<from||(Date.parse(to)-Date.parse(from))/86400000+1>1096||!hour(startHour)||!hour(endHour)||startHour===endHour)throw new ApiError('Izberi veljavno obdobje do 1096 dni in različni uri od 0 do 23.');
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
