// SPDX-License-Identifier: AGPL-3.0-or-later
// Spoken queue calls for the queue display (kiosk app) and for staff
// computers that say the calls of their unit (web and desktop app).
/// <reference types="vite/client" />
import { defaultPack } from './pack.js';
import { Announcer } from './voice.js';

export { callPlan, callText } from './announce.js';
export { Announcer, type VoiceManifest, type VoiceSource } from './voice.js';

/**
 * An announcer with the pack that ships with Rosela, or the pack at
 * `VITE_ROSELA_VOICE_URL` (a manifest URL) when an installation uses its own.
 */
export function createAnnouncer(): Announcer {
	const url = import.meta.env.VITE_ROSELA_VOICE_URL as string | undefined;
	return new Announcer(url || defaultPack);
}
