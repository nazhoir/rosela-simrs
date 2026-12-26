// SPDX-License-Identifier: AGPL-3.0-or-later
// The default voice pack, bundled by Vite: the manifest is part of the code
// and the two audio files become hashed assets of the app that uses them.
/// <reference types="vite/client" />
import manifest from '../pack/manifest.json';
import mp3 from '../pack/voice.mp3?url';
import ogg from '../pack/voice.ogg?url';
import type { VoiceManifest, VoiceSource } from './voice.js';

export const defaultPack: VoiceSource = {
	manifest: manifest as unknown as VoiceManifest,
	files: { ogg, mp3 }
};
