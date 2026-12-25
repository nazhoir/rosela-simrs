// SPDX-License-Identifier: AGPL-3.0-or-later
// Says the queue calls of chosen units on this computer, for units whose
// calls are said by their staff computers (Unit, Suara panggilan): the PC on
// a doctor's desk then calls the patient itself, with no queue display. The
// choice is kept on this computer only, per facility, so one computer per
// room speaks and a call is not heard twice.
import { createAnnouncer, type Announcer } from '@rosela/voice';
import { connectEvents } from './events.js';

type Called = {
	unit_id: string;
	unit_name: string;
	queue_code: string;
	call_voice?: string;
};

const key = (facility: string) => `rosela-call-voice:${facility}`;

class CallVoice {
	/** Units whose calls this computer says, in the active facility. */
	units = $state<string[]>([]);
	/** Whether the browser still blocks sound until the page is clicked. */
	locked = $state(false);
	#facility: string | null = null;
	#stop: (() => void) | null = null;
	#announcer: Announcer | null = null;

	/** Follows the active facility; call again when it changes. */
	attach(facility: string | null, allowed: boolean) {
		if (facility === this.#facility && this.#stop) return;
		this.#stop?.();
		this.#stop = null;
		this.#facility = facility;
		this.units = facility && allowed ? read(facility) : [];
		if (this.units.length) this.#start();
	}

	detach() {
		this.#stop?.();
		this.#stop = null;
		this.#facility = null;
		this.units = [];
	}

	/** Turns the calls of one unit on or off for this computer. */
	set(unitId: string, on: boolean) {
		if (!this.#facility) return;
		const next = on
			? [...new Set([...this.units, unitId])]
			: this.units.filter((u) => u !== unitId);
		this.units = next;
		localStorage.setItem(key(this.#facility), JSON.stringify(next));
		if (next.length && !this.#stop) this.#start();
		if (!next.length) {
			this.#stop?.();
			this.#stop = null;
		}
		// Turning it on is a click: sound is allowed from here on.
		if (on) void this.unlock().then(() => this.#announcer?.test());
	}

	/** Call from a click or key press; browsers allow sound only after one. */
	async unlock() {
		const a = this.#voice();
		this.locked = !(await a.unlock());
	}

	#voice(): Announcer {
		this.#announcer ??= createAnnouncer();
		return this.#announcer;
	}

	#start() {
		const a = this.#voice();
		void a.load();
		void a.unlock().then((ok) => (this.locked = !ok));
		this.#stop = connectEvents(
			{
				onEvent: (e) => {
					if (e.name !== 'queue.called') return;
					const c = e.data as Called;
					if (!this.units.includes(c.unit_id)) return;
					if (c.call_voice !== 'workstation' && c.call_voice !== 'both') return;
					void a.call(c.queue_code, c.unit_name);
				}
			},
			`/api/v1/facilities/${this.#facility}/queue/events`
		);
	}
}

function read(facility: string): string[] {
	try {
		const v: unknown = JSON.parse(localStorage.getItem(key(facility)) ?? '[]');
		return Array.isArray(v) ? v.filter((x): x is string => typeof x === 'string') : [];
	} catch {
		return [];
	}
}

export const callVoice = new CallVoice();
