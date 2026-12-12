import type { RequestHandler } from './$types';
import { startGoogle } from '#lib/server/auth-session.js';

export const POST: RequestHandler = startGoogle;
