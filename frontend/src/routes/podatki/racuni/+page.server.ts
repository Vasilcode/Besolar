import { fail, redirect, type RequestEvent } from '@sveltejs/kit';
import { API_HMAC_KEY, BACKEND_URL } from '$app/env/private';
import { proxyApi } from '#lib/server/api-proxy.js';
import { readLimitedBody } from '#lib/server/integrity.js';
import type { Actions, PageServerLoad } from './$types';

interface Bill {
	id: number;
	from: string;
	to: string;
	days: number;
	amountEur: string;
	energyKwh: string | null;
}

interface Overview {
	bills: Bill[];
	recentDifferenceEur: string | null;
}

interface Draft {
	from: string;
	to: string;
	amountEur: string;
	energyKwh: string;
}

const pagePath = '/podatki/racuni';

async function api(event: RequestEvent, path: string, payload?: object) {
	const headers = new Headers();
	const cookie = event.request.headers.get('cookie');
	if (cookie !== null) headers.set('cookie', cookie);
	if (payload) {
		headers.set('content-type', 'application/json');
		headers.set('origin', event.request.headers.get('origin') ?? '');
	}
	return proxyApi(new Request(new URL(`/api/${path}`, event.url), {
		method: payload ? 'POST' : 'GET',
		headers,
		body: payload ? JSON.stringify(payload) : undefined,
		signal: event.request.signal
	}), path, { backendUrl: BACKEND_URL, key: API_HMAC_KEY, clientIp: event.getClientAddress() });
}

export const load: PageServerLoad = async (event) => {
	const { user } = await event.parent();
	const success = event.url.searchParams.get('stanje');
	const notice = success === 'shranjen' ? 'Račun je shranjen.'
		: success === 'posodobljen' ? 'Spremembe so shranjene.'
		: success === 'izbrisan' ? 'Račun je izbrisan.' : '';
	const empty = { bills: [] as Bill[], recentDifferenceEur: null, edit: null, remove: null, notice: '', loadError: '' };
	if (!user) return empty;

	const response = await api(event, 'bills');
	const overview: Overview | null = response.ok ? await response.json().catch(() => null) : null;
	if (!overview || !Array.isArray(overview.bills)) {
		return { ...empty, loadError: 'Seznama računov trenutno ni mogoče naložiti.' };
	}
	const edit = overview.bills.find((bill) => String(bill.id) === event.url.searchParams.get('uredi')) ?? null;
	const remove = overview.bills.find((bill) => String(bill.id) === event.url.searchParams.get('izbrisi')) ?? null;
	return { ...overview, edit, remove, notice, loadError: '' };
};

const formError = (status: number, message: string, options: {
	draft?: Draft;
	id?: string;
	duplicate?: boolean;
	deleting?: boolean;
} = {}) => fail(status, { message, ...options });

async function readForm(event: RequestEvent) {
	if (event.request.headers.get('origin') !== event.url.origin) {
		return formError(403, 'Izvor zahteve ni dovoljen. Osvežite stran in poskusite znova.');
	}
	if (event.request.headers.get('content-type')?.split(';')[0].trim() !== 'application/x-www-form-urlencoded') {
		return formError(415, 'Za vnos računa uporabite obrazec.');
	}
	try {
		return new URLSearchParams((await readLimitedBody(event.request, 4096)).toString('utf8'));
	} catch {
		return formError(413, 'Vnos je predolg. Preverite vpisane podatke.');
	}
}

function validId(id: string) {
	return /^[1-9]\d{0,9}$/.test(id) && Number(id) <= 4_294_967_295;
}

async function submittedError(response: Response, options: Parameters<typeof formError>[2]) {
	const body: { error?: string } | null = await response.json().catch(() => null);
	return formError(response.status, body?.error ?? 'Računa trenutno ni mogoče obdelati.', options);
}

export const actions = {
	save: async (event) => {
		const fields = await readForm(event);
		if (!(fields instanceof URLSearchParams)) return fields;
		const draft = {
			from: fields.get('from') ?? '',
			to: fields.get('to') ?? '',
			amountEur: fields.get('amountEur') ?? '',
			energyKwh: fields.get('energyKwh') ?? ''
		};
		const id = fields.get('id') ?? '';
		if (id && !validId(id)) return formError(400, 'Izbranega računa ni mogoče najti.');
		const response = await api(event, id ? `bills/${id}/update` : 'bills', {
			...draft,
			allowDuplicate: fields.get('confirmDuplicate') === 'yes'
		});
		if (!response.ok) return submittedError(response, { draft, id, duplicate: response.status === 409 });
		redirect(303, `${pagePath}?stanje=${id ? 'posodobljen' : 'shranjen'}#seznam`);
	},
	remove: async (event) => {
		const fields = await readForm(event);
		if (!(fields instanceof URLSearchParams)) return fields;
		const id = fields.get('id') ?? '';
		if (!validId(id)) return formError(400, 'Izbranega računa ni mogoče najti.');
		const response = await api(event, `bills/${id}/delete`, {});
		if (!response.ok) return submittedError(response, { id, deleting: true });
		redirect(303, `${pagePath}?stanje=izbrisan#seznam`);
	}
} satisfies Actions;
