import type { DailyMeasurement } from '../types/energy.js';

export function dailyPlot(measurements: DailyMeasurement[], startUtc: string, endUtc: string, intervalMinutes: number) {
	const start = Date.parse(startUtc);
	const end = Date.parse(endUtc);
	const values = measurements.map((row) => Number(row.value));
	const low = Math.min(0, ...values);
	const high = Math.max(0, ...values);
	const range = high - low || 1;
	const minimum = low < 0 ? low - range * 0.1 : 0;
	const maximum = high > 0 ? high + range * 0.1 : low < 0 ? 0 : 1;
	const segments: { row: DailyMeasurement; x: number; y: number }[][] = [];
	let previous = -Infinity;
	for (const row of measurements) {
		const timestamp = Date.parse(row.timestamp);
		if (!segments.length || timestamp - previous > intervalMinutes * 60_000 * 1.5) segments.push([]);
		segments.at(-1)!.push({ row, x: (timestamp - start) / (end - start), y: (Number(row.value) - minimum) / (maximum - minimum) });
		previous = timestamp;
	}
	const ticks = [];
	for (let timestamp = start; timestamp < end; timestamp += 4 * 3_600_000) ticks.push(timestamp);
	ticks.push(end);
	return { minimum, maximum, segments, ticks, start, end };
}

export function localTime(timestamp: string | number, withOffset = false): string {
	return new Intl.DateTimeFormat('sl-SI', {
		timeZone: 'Europe/Ljubljana', hour: '2-digit', minute: '2-digit',
		...(withOffset ? { timeZoneName: 'shortOffset' as const } : {})
	}).format(new Date(timestamp));
}
