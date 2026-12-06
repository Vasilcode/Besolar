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
