// SPDX-License-Identifier: AGPL-3.0-or-later
// What everyone who is signed in sees of an update of the server: when it
// stops, that it is away, and that a new version is up. The page itself
// stays loaded in the browser while the server is away.
import type { Schemas } from '@rosela/api-client';
import { api } from './api.js';
import { appUpdate, desktop, isDesktopApp, type AppUpdateOffer } from './desktop.js';

const WATCH_MS = 5_000;

class ServerUpdate {
	notice = $state<Schemas['UpdateNotice'] | null>(null);
	/** True while the server does not answer during an update. */
	away = $state(false);
	/** The version that came up since this page was loaded. */
	newVersion = $state<string | null>(null);
	/** The server's version of the desktop app, when this one is older. */
	appOffer = $state<AppUpdateOffer | null>(null);
	#loadedWith: string | null = null;
	#timer: ReturnType<typeof setTimeout> | undefined;

	/** Called after signing in, on each update event and on reconnecting. */
	async refresh(): Promise<void> {
		// The single-PC server is updated together with its app.
		if (desktop.isLocal) return;
		clearTimeout(this.#timer);
		try {
			const { data: health } = await api.GET('/api/v1/health');
			if (!health) throw new Error('away');
			this.#loadedWith ??= health.version;
			// The desktop app brings its own pages: loading again changes nothing.
			if (isDesktopApp) void this.#checkApp(health.version);
			else if (health.version !== this.#loadedWith) this.newVersion = health.version;
			const { data } = await api.GET('/api/v1/system/update/notice');
			this.notice = data ?? null;
			this.away = false;
		} catch {
			this.away = this.notice !== null;
		}
		if (this.notice) this.#timer = setTimeout(() => void this.refresh(), WATCH_MS);
	}

	async #checkApp(serverVersion: string) {
		if (!desktop.present || serverVersion === desktop.version) return;
		// Only an offer: an older app goes on working with a newer server.
		this.appOffer = await appUpdate.check(serverVersion).catch(() => null);
	}

	stop() {
		clearTimeout(this.#timer);
		this.notice = null;
		this.away = false;
	}
}

export const serverUpdate = new ServerUpdate();
