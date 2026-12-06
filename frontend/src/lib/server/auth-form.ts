import { BodyLimitError, readLimitedBody } from './integrity.ts';

export class AuthFormError extends Error {
	readonly status: number;
	readonly email: string;
	readonly formName: string;
	constructor(status: number, message: string, email = '', formName = '') {
		super(message);
		this.name = 'AuthFormError';
		this.status = status;
		this.email = email;
		this.formName = formName;
	}
}

export async function parseAuthForm(request: Request, registration: boolean): Promise<Record<string, string>> {
	const contentType = request.headers.get('content-type') ?? '';
	if (!['application/x-www-form-urlencoded', 'multipart/form-data'].includes(contentType.split(';')[0].trim().toLowerCase())) {
		throw new AuthFormError(415, 'Uporabite obrazec za prijavo.');
	}
	const maximum = 64 * 1024;
	const length = request.headers.get('content-length');
	if (length && /^\d+$/.test(length) && Number(length) > maximum) throw new AuthFormError(413, 'Obrazec je prevelik.');
	let form: FormData;
	try {
		const body = await readLimitedBody(request, maximum);
		form = await new Response(new Uint8Array(body), { headers: { 'content-type': contentType } }).formData();
	} catch (error) {
		throw new AuthFormError(error instanceof BodyLimitError ? 413 : 400,
			error instanceof BodyLimitError ? 'Obrazec je prevelik.' : 'Obrazca ni mogoče prebrati. Osvežite stran in poskusite znova.');
	}
	const text = (key: string) => {
		const values = form.getAll(key);
		if (values.length !== 1 || typeof values[0] !== 'string') throw new AuthFormError(400, 'Preverite podatke v obrazcu.');
		return values[0];
	};
	const email = text('email').trim(), password = text('password'), name = registration ? text('name').trim() : '';
	if (!email || email.length > 255 || !password || password.length > 128 || registration && (!name || name.length > 255)) {
		throw new AuthFormError(400, 'Preverite ime, e-poštni naslov in geslo.', email.slice(0, 255), name.slice(0, 255));
	}
	if (registration && password.length < 12) throw new AuthFormError(400, 'Geslo mora imeti od 12 do 128 znakov.', email, name);
	return registration ? { email, password, name } : { email, password };
}
