// SPDX-License-Identifier: AGPL-3.0-or-later
import {
	createRoselaClient,
	tokensFromLogin,
	type NativeTokens,
	type Schemas
} from '@rosela/api-client';
import { desktop as desktopApp } from './desktop.js';

let csrfToken: string | null = null;

export function setCsrfToken(token: string | null) {
	csrfToken = token;
}

/**
 * Inside the Tauri desktop shell the web build talks to the hospital's API
 * on another origin, so it signs in as a native client: a 15-minute access
 * token and a refresh token, kept in memory only (sign in again after the
 * app restarts). The device ID is not secret and is kept in local storage.
 */
const desktop =
	typeof window !== 'undefined' &&
	(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;
const DEVICE_KEY = 'rosela-device';
/** True inside the Tauri desktop shell. */
export const isDesktop = desktop;
let tokens: NativeTokens | null = null;

/** Keeps what a login or second-factor response handed out. */
export function rememberLogin(body: Schemas['LoginResponse']) {
	setCsrfToken(body.csrf_token);
	if (!desktop) return;
	tokens = tokensFromLogin(body);
	if (body.device_id) localStorage.setItem(DEVICE_KEY, body.device_id);
}

/** Headers that sign a request made outside the API client (event stream). */
export function authHeaders(): Record<string, string> {
	if (!desktop) return {};
	const headers: Record<string, string> = { 'X-Rosela-Client': 'native' };
	const device = localStorage.getItem(DEVICE_KEY);
	if (device) headers['X-Rosela-Device'] = device;
	if (tokens) headers.Authorization = `Bearer ${tokens.accessToken}`;
	return headers;
}

/**
 * The desktop app gives the address at run time: the hospital's server, or
 * the single-PC server on this computer. Older builds set it at build time.
 */
export const apiBase = desktopApp.apiUrl ?? import.meta.env.VITE_ROSELA_API_URL ?? '';

/**
 * The address of the Rosela server as people and other systems reach it.
 * In a browser that is the page's own origin. The desktop app's pages live
 * at its own origin (tauri://localhost, or http://tauri.localhost on
 * Windows), which means nothing outside the app, so there it is the server
 * the app talks to.
 */
export function serverOrigin(): string {
	if (apiBase) {
		try {
			return new URL(apiBase).origin;
		} catch {
			// Not an absolute address: fall back to the page's origin.
		}
	}
	return typeof window === 'undefined' ? '' : window.location.origin;
}

export function forgetLogin() {
	setCsrfToken(null);
	tokens = null;
}

/**
 * The API is same-origin behind Caddy (and behind the Vite proxy during
 * development). The desktop app uses `apiBase` (see above).
 */
export const api = createRoselaClient({
	baseUrl: apiBase,
	native: desktop,
	tokenStore: desktop
		? {
				get: () => tokens,
				set: (t) => {
					tokens = t;
				}
			}
		: undefined,
	getDeviceId: () => (desktop ? localStorage.getItem(DEVICE_KEY) : null),
	getCsrfToken: () => csrfToken
});
