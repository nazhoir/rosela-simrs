// SPDX-License-Identifier: Apache-2.0
/**
 * Typed client for the Rosela-SIMRS API. Types come from the committed
 * OpenAPI document; never write API types by hand.
 *
 * Browsers authenticate with the HttpOnly session cookie plus the
 * `X-CSRF-Token` header. Native clients (desktop, mobile) send
 * `X-Rosela-Client: native`, receive a token at login and send it as a
 * bearer token. Uses only `fetch`, so it runs in browsers, Tauri and
 * React Native alike.
 */
import createClient, { type Middleware } from 'openapi-fetch';
import type { components, paths } from './schema';

export type { components, paths };
export type Schemas = components['schemas'];

export interface RoselaClientOptions {
	/** API origin, for example `https://simrs.rs.example`. Empty = same origin. */
	baseUrl?: string;
	/** Native clients keep the token themselves instead of a cookie. */
	native?: boolean;
	/** Returns the current bearer token (native clients). */
	getToken?: () => string | null | undefined;
	/** Returns the CSRF token from the login or `/auth/me` response (browsers). */
	getCsrfToken?: () => string | null | undefined;
	fetch?: typeof fetch;
}

const UNSAFE = new Set(['POST', 'PUT', 'PATCH', 'DELETE']);

export function createRoselaClient(options: RoselaClientOptions = {}) {
	const client = createClient<paths>({
		baseUrl: options.baseUrl ?? '',
		credentials: options.native ? 'omit' : 'include',
		fetch: options.fetch
	});
	const auth: Middleware = {
		onRequest({ request }) {
			if (options.native) {
				request.headers.set('X-Rosela-Client', 'native');
				const token = options.getToken?.();
				if (token) request.headers.set('Authorization', `Bearer ${token}`);
			} else if (UNSAFE.has(request.method)) {
				const csrf = options.getCsrfToken?.();
				if (csrf) request.headers.set('X-CSRF-Token', csrf);
			}
			return request;
		}
	};
	client.use(auth);
	return client;
}

export type RoselaClient = ReturnType<typeof createRoselaClient>;
