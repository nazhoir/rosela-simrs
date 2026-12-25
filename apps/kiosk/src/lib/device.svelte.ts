// SPDX-License-Identifier: AGPL-3.0-or-later
// The kiosk or queue display signs in as a device, not as a person: an
// admin adds it under Perangkat and types the one-time pairing code here.
// The device token is kept on this machine only.
import type { Schemas } from '@rosela/api-client';
import { errorText } from '@rosela/i18n';

export const TOKEN_KEY = 'rosela-device-token';
export const base = import.meta.env.VITE_ROSELA_API_URL ?? '';

class DeviceState {
	me = $state<Schemas['DeviceSelf'] | null>(null);
	checked = $state(false);

	async load() {
		const token = localStorage.getItem(TOKEN_KEY);
		if (!token) {
			this.checked = true;
			return;
		}
		try {
			const res = await fetch(`${base}/api/v1/devices/me`, {
				headers: { Authorization: `Device ${token}` }
			});
			if (res.status === 401) localStorage.removeItem(TOKEN_KEY);
			this.me = res.ok ? ((await res.json()) as Schemas['DeviceSelf']) : null;
		} catch {
			// Offline: keep the token and try again on the next start.
			this.me = null;
		}
		this.checked = true;
	}

	/**
	 * Reads the device's units and mode again after an admin changed them.
	 * Keeps what it had when the network is down.
	 */
	async refresh() {
		const token = localStorage.getItem(TOKEN_KEY);
		if (!token) return;
		try {
			const res = await fetch(`${base}/api/v1/devices/me`, {
				headers: { Authorization: `Device ${token}` }
			});
			if (res.ok) this.me = (await res.json()) as Schemas['DeviceSelf'];
		} catch {
			// Offline: the next event or start tries again.
		}
	}

	/** Returns an Indonesian error message, or null when paired. */
	async pair(code: string): Promise<string | null> {
		try {
			const res = await fetch(`${base}/api/v1/devices/pair`, {
				method: 'POST',
				headers: { 'content-type': 'application/json' },
				body: JSON.stringify({ pairing_code: code })
			});
			const body: unknown = await res.json();
			if (!res.ok) return errorText(body);
			const paired = body as Schemas['DevicePaired'];
			localStorage.setItem(TOKEN_KEY, paired.device_token);
			this.me = paired.device;
			return null;
		} catch (e) {
			return errorText(e);
		}
	}
}

export const device = new DeviceState();
