// SPDX-License-Identifier: AGPL-3.0-or-later
import { createRoselaClient } from '@rosela/api-client';

let csrfToken: string | null = null;

export function setCsrfToken(token: string | null) {
	csrfToken = token;
}

/**
 * The API is same-origin behind Caddy (and behind the Vite proxy during
 * development). The desktop build sets the
 * hospital's API address at build time (VITE_ROSELA_API_URL).
 */
export const api = createRoselaClient({
	baseUrl: import.meta.env.VITE_ROSELA_API_URL ?? '',
	getCsrfToken: () => csrfToken
});
