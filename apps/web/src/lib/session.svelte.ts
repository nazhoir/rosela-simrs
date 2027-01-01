// SPDX-License-Identifier: AGPL-3.0-or-later
// The signed-in user and the active facility. Every facility-scoped page
// reads `session.facilityId`; switching facility changes what is shown.
import type { Schemas } from '@rosela/api-client';
import { api, forgetLogin, setCsrfToken } from './api.js';
import { connectEvents } from './events.js';
import { serverUpdate } from './server-update.svelte.js';

const FACILITY_KEY = 'rosela-facility';

class Session {
	me = $state<Schemas['Me'] | null>(null);
	facilityId = $state<string | null>(null);
	loaded = $state(false);
	/** Unread security notices (new-device sign-ins and the like). */
	unreadNotices = $state(0);
	/** Set when this session was ended elsewhere (another device, expiry). */
	ended = $state(false);
	/** Bumped on each new security notice, so open pages reload their list. */
	noticeVersion = $state(0);
	#stopEvents: (() => void) | null = null;

	get facility() {
		return this.me?.facilities.find((f) => f.facility.id === this.facilityId) ?? null;
	}

	/** True when the user holds `permission` in the active facility. */
	can(permission: string): boolean {
		return this.facility?.permissions.includes(permission) ?? false;
	}

	/** Loads `/auth/me`. Returns false when not signed in. */
	async load(): Promise<boolean> {
		const { data } = await api.GET('/api/v1/auth/me');
		this.loaded = true;
		if (!data) {
			this.me = null;
			setCsrfToken(null);
			return false;
		}
		this.me = data;
		setCsrfToken(data.csrf_token);
		const saved = localStorage.getItem(FACILITY_KEY);
		const ids = data.facilities.map((f) => f.facility.id);
		this.facilityId = saved && ids.includes(saved) ? saved : (ids[0] ?? null);
		await this.loadNotices();
		this.#listen();
		void serverUpdate.refresh();
		return true;
	}

	#listen() {
		this.#stopEvents?.();
		this.ended = false;
		this.#stopEvents = connectEvents({
			onEvent: (event) => {
				if (event.name === 'notification') {
					void this.loadNotices();
					this.noticeVersion++;
				} else if (event.name === 'system.update') {
					void serverUpdate.refresh();
				} else if (event.name === 'session.ended') {
					const ids = (event.data as { session_ids?: string[] }).session_ids ?? [];
					if (this.me && ids.includes(this.me.session_id)) this.#end();
				}
			},
			onReconnect: () => {
				void this.loadNotices();
				void serverUpdate.refresh();
			}
		});
	}

	#end() {
		this.#stopEvents?.();
		this.#stopEvents = null;
		serverUpdate.stop();
		this.me = null;
		this.ended = true;
		forgetLogin();
	}

	async loadNotices() {
		const { data } = await api.GET('/api/v1/auth/notifications');
		this.unreadNotices = data?.items.filter((n) => !n.read_at).length ?? 0;
	}

	selectFacility(id: string) {
		this.facilityId = id;
		localStorage.setItem(FACILITY_KEY, id);
	}

	async logout() {
		this.#stopEvents?.();
		this.#stopEvents = null;
		serverUpdate.stop();
		await api.POST('/api/v1/auth/logout');
		this.me = null;
		forgetLogin();
	}
}

export const session = new Session();
