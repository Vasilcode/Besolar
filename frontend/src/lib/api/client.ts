import type { DailyMeasurements, MeasurementSeries, Meter } from '#lib/types/energy.js';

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

async function request(path: string, fetcher: Fetcher, signal?: AbortSignal): Promise<unknown> {
	const timeout = AbortSignal.timeout(8_000);
	const requestSignal = signal ? AbortSignal.any([signal, timeout]) : timeout;

	try {
		const response = await fetcher(path, {
			headers: { Accept: 'application/json' },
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
		|| data.timezone !== 'Europe/Ljubljana' || !Number.isInteger(data.intervalMinutes)
		|| Number(data.intervalMinutes) < 1 || Number(data.intervalMinutes) > 1440
		|| !isUtcTimestamp(data.startUtc) || !isUtcTimestamp(data.endUtc) || !Array.isArray(data.series)) throw invalid();
	const start = Date.parse(data.startUtc);
	const end = Date.parse(data.endUtc);
	if (end <= start || end - start > 26 * 3_600_000) throw invalid();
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
			if (timestamp < start || timestamp >= end || timestamp < previous) throw invalid();
			previous = timestamp;
			ids.add(row.id);
			return { id: row.id, timestamp: row.timestamp, value: row.value,
				hasQualityFlags: row.hasQualityFlags, readingQualities: row.readingQualities };
		});
		return { readingType: item.readingType, label: item.label, unit: item.unit,
			quantity: item.quantity, direction: item.direction, measurements } as MeasurementSeries;
	});
	return { meter: { id: meterId, name: data.meter.name }, date, timezone: data.timezone,
		intervalMinutes: Number(data.intervalMinutes), startUtc: data.startUtc, endUtc: data.endUtc, series };
}
