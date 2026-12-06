import type { DailyMeasurement } from '../types/energy.js';

const clock = new Intl.DateTimeFormat('sl-SI', { timeZone: 'Europe/Ljubljana', hour: '2-digit', minute: '2-digit' });
const clockWithOffset = new Intl.DateTimeFormat('sl-SI', { timeZone: 'Europe/Ljubljana', hour: '2-digit', minute: '2-digit', timeZoneName: 'shortOffset' });
const offset = new Intl.DateTimeFormat('en', { timeZone: 'Europe/Ljubljana', timeZoneName: 'shortOffset' });

export function dailyPlot(measurements: DailyMeasurement[], startUtc: string, endUtc: string, intervalMinutes: number) {
	const start = Date.parse(startUtc);
	const end = Date.parse(endUtc);
	let low = 0;
	let high = 0;
	let previous = -Infinity;
	let group = -1;
	const data = measurements.map((row) => {
		const time = Date.parse(row.timestamp) - intervalMinutes * 60_000;
		const value = Number(row.value);
		low = Math.min(low, value);
		high = Math.max(high, value);
		if (time - previous > intervalMinutes * 60_000 * 1.5) group += 1;
		previous = time;
		return { row, time, value, group };
	});
	const range = high - low || 1;
	const ticks: number[] = [];
	for (let time = start; time < end; time += 4 * 3_600_000) ticks.push(time);
	ticks.push(end);
	return { data, minimum: low < 0 ? low - range * 0.1 : 0,
		maximum: high > 0 ? high + range * 0.1 : low < 0 ? 0 : 1, ticks, start, end };
}

export function localTime(timestamp: string | number, withOffset = false): string {
	return (withOffset ? clockWithOffset : clock).format(new Date(timestamp));
}

export function utcOffset(timestamp: number): string {
	return offset.formatToParts(new Date(timestamp)).find((part) => part.type === 'timeZoneName')?.value ?? '';
}

export function decimalLabel(value: string): string {
	const [whole, fraction] = value.split('.');
	return whole.replace(/\B(?=(\d{3})+(?!\d))/g, '.') + (fraction ? `,${fraction}` : '');
}

export function intervalLabel(endUtc: string, intervalMinutes: number): string {
	return `${localTime(Date.parse(endUtc) - intervalMinutes * 60_000, true)} – ${localTime(endUtc, true)}`;
}

export function metricLabel(value: string | null | undefined, places = 3): string {
	if (value === null || value === undefined) return '—';
	const negative = value.startsWith('-');
	const [whole, fraction = ''] = (negative ? value.slice(1) : value).split('.');
	const kept = fraction.slice(0, places).padEnd(places, '0');
	const rest = fraction.slice(places);
	let scaled = BigInt(whole + kept);
	if (rest && (rest[0] > '5' || rest[0] === '5' && (/[1-9]/.test(rest.slice(1)) || scaled % 2n === 1n))) scaled += 1n;
	const digits = scaled.toString().padStart(places + 1, '0');
	const rounded = places ? `${digits.slice(0, -places)}.${digits.slice(-places).replace(/0+$/, '')}`.replace(/\.$/, '') : digits;
	return decimalLabel((negative && scaled !== 0n ? '-' : '') + rounded);
}

export interface IntervalPoint {
 time:number;end:number;value:number|null;row:DailyMeasurement|null;
 reason:'usable'|'missing'|'duplicate'|'invalid';
}

export function dailyIntervals(measurements:DailyMeasurement[],startUtc:string,endUtc:string,intervalMinutes:number):IntervalPoint[] {
 const start=Date.parse(startUtc),end=Date.parse(endUtc),step=intervalMinutes*60_000;
 if(!Number.isFinite(start)||!Number.isFinite(end)||step<=0||end<=start||!Number.isInteger((end-start)/step)||(end-start)/step>1440)return [];
 const byTime=new Map<number,DailyMeasurement[]>();
 for(const row of measurements){const time=Date.parse(row.timestamp);if(time>start&&time<=end&&(time-start)%step===0){const rows=byTime.get(time)??[];rows.push(row);byTime.set(time,rows);}}
 return Array.from({length:(end-start)/step},(_,i)=>{
  const time=start+i*step,finish=time+step,rows=byTime.get(finish)??[],row=rows.length===1?rows[0]:null;
  const invalid=row!==null&&(!Number.isFinite(Number(row.value))||(row.value.startsWith('-')&&!/^-0+(?:\.0+)?$/.test(row.value)));
  const reason=rows.length===0?'missing':rows.length>1?'duplicate':invalid?'invalid':'usable';
  return {time,end:finish,row,value:reason==='usable'?Number(row!.value):null,reason};
 });
}

export function intervalClock(points:IntervalPoint[],endUtc:string) {
 const end=Date.parse(endUtc),occurrences=new Map<string,number>();
 for(const point of points){const label=localTime(point.time);occurrences.set(label,(occurrences.get(label)??0)+1);}
 const ambiguous=(time:number)=>(occurrences.get(localTime(time))??0)>1;
 const tickLabel=(time:number)=>time===end?'24:00':localTime(time)+(ambiguous(time)?`\n${utcOffset(time)}`:'');
 const ticks=points.filter(p=>{
  const label=localTime(p.time),[hour,minute]=label.split(':').map(Number);
  return minute===0&&(hour%4===0||ambiguous(p.time));
 }).map(p=>p.time);
 if(points.length)ticks.push(end);
 return {ticks,tickLabel,intervalLabel:(point:IntervalPoint)=>{
  const offsets=ambiguous(point.time)||ambiguous(point.end)||utcOffset(point.time)!==utcOffset(point.end);
  return `${localTime(point.time,offsets)} – ${point.end===end?'24:00':localTime(point.end,offsets)}`;
 }};
}

export function dailyIntervalLabel(end:string,startUtc:string,endUtc:string,intervalMinutes:number):string {
 const points=dailyIntervals([],startUtc,endUtc,intervalMinutes),point=points.find(p=>p.end===Date.parse(end));
 return point?intervalClock(points,endUtc).intervalLabel(point):'Interval ni na voljo';
}
