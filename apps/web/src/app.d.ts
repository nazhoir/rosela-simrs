// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="vite/client" />
// See https://svelte.dev/docs/kit/types#app.d.ts
declare global {
	namespace App {}
	interface Window {
		__TAURI_INTERNALS__?: unknown;
	}
}

export {};
