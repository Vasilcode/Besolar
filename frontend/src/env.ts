import { defineEnvVars } from '@sveltejs/kit/env';

export const variables = defineEnvVars({
	BACKEND_URL: {
		schema: (value) => value ?? 'http://127.0.0.1:3000'
	},
	API_HMAC_KEY: {
		schema: (value) => {
			if (value === undefined) return undefined;
			if (!/^[a-f\d]{64}$/i.test(value)) throw new Error('API_HMAC_KEY mora vsebovati 64 šestnajstiških znakov.');
			return value;
		}
	}
});
