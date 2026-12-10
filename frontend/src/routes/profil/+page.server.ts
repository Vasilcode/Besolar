import { fail, redirect } from '@sveltejs/kit';
import type { Actions } from './$types';
import { VIEW_MODE_COOKIE, submittedViewMode } from '#lib/preferences/view-mode.js';
import { readLimitedBody } from '#lib/server/integrity.js';

export const actions = {
 default: async ({ request, url, cookies }) => {
  if (request.headers.get('origin') !== url.origin) return fail(403, { message: 'Izvor zahteve ni dovoljen. Osvežite stran in poskusite znova.' });
  if (request.headers.get('content-type')?.split(';')[0].trim() !== 'application/x-www-form-urlencoded') return fail(415, { message: 'Pogled izberite v spodnjem obrazcu.' });
  let body: Buffer;
  try { body = await readLimitedBody(request, 2048); }
  catch { return fail(413, { message: 'Zahteva za spremembo pogleda je prevelika.' }); }
  const viewMode = submittedViewMode(new URLSearchParams(body.toString('utf8')));
  if (!viewMode) return fail(400, { message: 'Izberite pogled Elektrarna Lite ali Elektrarna Pro.' });
  cookies.set(VIEW_MODE_COOKIE, viewMode, { path: '/', httpOnly: true, secure: url.protocol === 'https:', sameSite: 'lax', maxAge: 60 * 60 * 24 * 365 });
  redirect(303, '/');
 }
} satisfies Actions;
