import type { Coverage, PeriodAnalytics } from '../types/energy.js';

export interface HeatCell {
 key: string;
 startUtc: string;
 endUtc: string;
 value: string | null;
 coverage: Coverage;
}
export interface HeatRow { date: string; hours: HeatCell[][]; }

const local = new Intl.DateTimeFormat('en-GB', {
 timeZone: 'Europe/Ljubljana', year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', hourCycle: 'h23'
});
export function shiftDate(date: string, days: number): string {
 const value = new Date(`${date}T00:00:00Z`);
 value.setUTCDate(value.getUTCDate() + days);
 return value.toISOString().slice(0, 10);
}
export function heatmapWindow(from: string, to: string, end = to) {
 const last = end < from ? from : end > to ? to : end;
 const first = shiftDate(last, -30);
 return { from: first < from ? from : first, to: last };
}
export function heatmapRows(result: PeriodAnalytics, direction: 'import' | 'export'): HeatRow[] {
 if (result.resolution !== 'hour') throw new Error('Toplotni zemljevid potrebuje urne skupine.');
 const rows: HeatRow[] = [];
 const byDate = new Map<string, HeatRow>();
 for (let date = result.from; date <= result.to; date = shiftDate(date, 1)) {
  const row: HeatRow = { date, hours: Array.from({ length: 24 }, () => []) };
  rows.push(row); byDate.set(date, row);
 }
 for (const bucket of result.buckets) {
  const parts = Object.fromEntries(local.formatToParts(new Date(bucket.startUtc)).map(p => [p.type, p.value]));
  const row = byDate.get(`${parts.year}-${parts.month}-${parts.day}`);
  const analysis = bucket.series.find(s => s.quantity === 'energy' && s.direction === direction)?.analysis;
  if (!row || !analysis) throw new Error('Urne skupine niso usklajene z lokalnim koledarjem.');
  row.hours[Number(parts.hour)].push({ key: bucket.startUtc, startUtc: bucket.startUtc, endUtc: bucket.endUtc,
   value: analysis.available.energyKwh, coverage: analysis.coverage });
 }
 return rows;
}
export function heatLevel(value: string | null, maximum: number): number | null {
 if (value === null) return null;
 const number = Number(value);
 if (number === 0) return 0;
 return Math.min(5, Math.max(1, Math.ceil(number / (maximum || 1) * 5)));
}
