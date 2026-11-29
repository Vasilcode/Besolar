import type { Meter } from '#lib/types/energy.js';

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
