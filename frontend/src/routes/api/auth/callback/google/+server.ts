import type { RequestHandler } from './$types';
import { finishGoogle } from '#lib/server/auth-session.js';

export const GET: RequestHandler = finishGoogle;
