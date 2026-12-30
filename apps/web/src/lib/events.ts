// SPDX-License-Identifier: AGPL-3.0-or-later
// The signed-in user's live events (`GET /api/v1/events`), read with the
// desktop shell's bearer token or the browser's cookie. Events sent while the
// stream was closed are not repeated, so `onReconnect` reloads what the page
// shows.
import { followEvents, type LiveEvent } from '@rosela/events';
import { api, apiBase, authHeaders } from './api.js';

export interface LiveEventHandlers {
	onEvent: (event: LiveEvent) => void;
	onReconnect?: () => void;
}

/**
 * Starts a stream (the user's own events, or another stream such as a
 * facility's queue); the returned function stops it.
 */
export function connectEvents(
	handlers: LiveEventHandlers,
	path: string = '/api/v1/events'
): () => void {
	let first = true;
	return followEvents({
		open: async (signal) => {
			// A cheap call first, so the desktop shell refreshes its token.
			const me = await api.GET('/api/v1/auth/me');
			if (me.response.status === 401) return null;
			const res = await fetch(`${apiBase}${path}`, {
				headers: { Accept: 'text/event-stream', ...authHeaders() },
				credentials: 'include',
				signal
			});
			return res.status === 401 ? null : res;
		},
		onOpen: () => {
			if (!first) handlers.onReconnect?.();
			first = false;
		},
		onEvent: handlers.onEvent
	});
}
