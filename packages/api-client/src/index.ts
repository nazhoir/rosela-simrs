// SPDX-License-Identifier: Apache-2.0
/**
 * Typed client for the Rosela-SIMRS API. Types come from the committed
 * OpenAPI document; never write API types by hand.
 *
 * Browsers authenticate with the HttpOnly session cookie plus the
 * `X-CSRF-Token` header. Native clients (desktop, mobile) send
 * `X-Rosela-Client: native` and receive a short-lived access token and a
 * refresh token at sign-in. With a `tokenStore`, the client refreshes the
 * access token before it expires and once more after a 401, then repeats
 * the request. Uses only `fetch`, so it runs in browsers, Tauri and React
 * Native alike.
 */
import createClient, { type Middleware } from 'openapi-fetch';
import type { components, paths } from './schema';

export type { components, paths };
export type Schemas = components['schemas'];

/** Tokens of a native session. `expiresAt` is a Unix time in milliseconds. */
export interface NativeTokens {
	accessToken: string;
	refreshToken: string | null;
	expiresAt: number;
}

/** Where a native client keeps its tokens (secure storage, memory). */
export interface TokenStore {
	get(): NativeTokens | null;
	set(tokens: NativeTokens | null): void | Promise<void>;
}

export interface RoselaClientOptions {
	/** API origin, for example `https://simrs.rs.example`. Empty = same origin. */
	baseUrl?: string;
	/** Native clients keep the token themselves instead of a cookie. */
	native?: boolean;
	/** Native clients: keeps and refreshes the access and refresh token. */
	tokenStore?: TokenStore;
	/** Returns the current bearer token (native clients without a store). */
	getToken?: () => string | null | undefined;
	/** Native clients: the device ID the API handed out at the first sign-in. */
	getDeviceId?: () => string | null | undefined;
	/** Returns the CSRF token from the login or `/auth/me` response (browsers). */
	getCsrfToken?: () => string | null | undefined;
	fetch?: typeof fetch;
}

const UNSAFE = new Set(['POST', 'PUT', 'PATCH', 'DELETE']);
/** Refresh this long before the access token expires. */
const REFRESH_EARLY_MS = 60_000;
/** Requests that must never trigger a refresh. */
const NO_REFRESH = /\/api\/v1\/auth\/(login|refresh|mfa\/verify)$/;
/** Sign-in and setup requests are never replayed (they hand out tokens). */
const NO_IDEMPOTENCY = /\/api\/v1\/(auth|setup)(\/|$)/;

/** Native tokens from a login, second-factor or refresh response. */
export function tokensFromLogin(
	body: Schemas['LoginResponse'],
	now: number = Date.now()
): NativeTokens | null {
	if (!body.access_token) return null;
	return {
		accessToken: body.access_token,
		refreshToken: body.refresh_token ?? null,
		expiresAt: now + (body.expires_in ?? 600) * 1000
	};
}

export function createRoselaClient(options: RoselaClientOptions = {}) {
	const baseUrl = options.baseUrl ?? '';
	const doFetch = options.fetch ?? globalThis.fetch.bind(globalThis);
	const client = createClient<paths>({
		baseUrl,
		credentials: options.native ? 'omit' : 'include',
		fetch: options.fetch
	});
	const store = options.tokenStore;
	const retries = new Map<string, Request>();
	// Unsafe requests with an Idempotency-Key, kept to repeat once when the
	// connection drops: the server answers a repeat with the first response.
	const resend = new Map<string, Request>();
	let refreshing: Promise<boolean> | null = null;

	/** Runs one refresh at a time; a second caller waits for the first. */
	function refresh(): Promise<boolean> {
		refreshing ??= (async () => {
			const current = store?.get();
			if (!current?.refreshToken) return false;
			const headers = new Headers({
				'content-type': 'application/json',
				'X-Rosela-Client': 'native'
			});
			const device = options.getDeviceId?.();
			if (device) headers.set('X-Rosela-Device', device);
			try {
				const res = await doFetch(
					new Request(`${baseUrl}/api/v1/auth/refresh`, {
						method: 'POST',
						headers,
						body: JSON.stringify({ refresh_token: current.refreshToken })
					})
				);
				if (!res.ok) {
					// The refresh token is spent or the session was ended.
					if (res.status === 401) await store?.set(null);
					return false;
				}
				await store?.set(tokensFromLogin((await res.json()) as Schemas['LoginResponse']));
				return true;
			} catch {
				return false;
			}
		})().finally(() => {
			refreshing = null;
		});
		return refreshing;
	}

	function bearer(): string | null | undefined {
		return store ? store.get()?.accessToken : options.getToken?.();
	}

	const auth: Middleware = {
		async onRequest({ request, id }) {
			if (
				UNSAFE.has(request.method) &&
				!NO_IDEMPOTENCY.test(new URL(request.url).pathname) &&
				!request.headers.has('Idempotency-Key')
			) {
				request.headers.set('Idempotency-Key', crypto.randomUUID());
			}
			if (options.native) {
				request.headers.set('X-Rosela-Client', 'native');
				const device = options.getDeviceId?.();
				if (device) request.headers.set('X-Rosela-Device', device);
				const tokens = store?.get();
				if (
					tokens?.refreshToken &&
					tokens.expiresAt - Date.now() < REFRESH_EARLY_MS &&
					!NO_REFRESH.test(new URL(request.url).pathname)
				) {
					await refresh();
				}
				const token = bearer();
				if (token) request.headers.set('Authorization', `Bearer ${token}`);
				if (store && !NO_REFRESH.test(new URL(request.url).pathname)) {
					retries.set(id, request.clone());
				}
			} else if (UNSAFE.has(request.method)) {
				const csrf = options.getCsrfToken?.();
				if (csrf) request.headers.set('X-CSRF-Token', csrf);
			}
			if (request.headers.has('Idempotency-Key')) resend.set(id, request.clone());
			return request;
		},
		async onResponse({ response, id }) {
			resend.delete(id);
			const original = retries.get(id);
			retries.delete(id);
			if (response.status !== 401 || !original) return response;
			// The access token may have expired between the check and the
			// request; refresh once and repeat the request.
			if (!(await refresh())) return response;
			const token = bearer();
			if (token) original.headers.set('Authorization', `Bearer ${token}`);
			return doFetch(original);
		},
		async onError({ id, error }) {
			retries.delete(id);
			const again = resend.get(id);
			resend.delete(id);
			// A dropped connection may have reached the server or not; the
			// same key makes the repeat safe either way.
			if (!again) return error instanceof Error ? error : undefined;
			return doFetch(again);
		}
	};
	client.use(auth);
	return client;
}

export type RoselaClient = ReturnType<typeof createRoselaClient>;
