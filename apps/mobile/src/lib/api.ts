// SPDX-License-Identifier: AGPL-3.0-or-later
import {
	createRoselaClient,
	tokensFromLogin,
	type NativeTokens,
	type Schemas
} from '@rosela/api-client';
import Constants from 'expo-constants';
import * as SecureStore from 'expo-secure-store';

const TOKENS_KEY = 'rosela.tokens';
const DEVICE_KEY = 'rosela.device';

/** The hospital's API origin: EXPO_PUBLIC_ROSELA_API_URL or app.json `extra.apiBaseUrl`. */
export const apiBaseUrl: string =
	process.env.EXPO_PUBLIC_ROSELA_API_URL ??
	(Constants.expoConfig?.extra?.apiBaseUrl as string | undefined) ??
	'';

let tokens: NativeTokens | null = null;
let deviceId: string | null = null;

/** Loads the tokens and device ID from the device's secure storage. */
export async function loadSession(): Promise<NativeTokens | null> {
	const raw = await SecureStore.getItemAsync(TOKENS_KEY);
	tokens = raw ? (JSON.parse(raw) as NativeTokens) : null;
	deviceId = await SecureStore.getItemAsync(DEVICE_KEY);
	return tokens;
}

export async function saveTokens(value: NativeTokens | null): Promise<void> {
	tokens = value;
	if (value) await SecureStore.setItemAsync(TOKENS_KEY, JSON.stringify(value));
	else await SecureStore.deleteItemAsync(TOKENS_KEY);
}

/** Keeps what a login or second-factor response handed out. */
export async function saveLogin(body: Schemas['LoginResponse']): Promise<void> {
	if (body.device_id) {
		deviceId = body.device_id;
		await SecureStore.setItemAsync(DEVICE_KEY, body.device_id);
	}
	await saveTokens(tokensFromLogin(body));
}

/**
 * Native client: bearer token, no cookies. The access token lasts 15 minutes
 * and is refreshed automatically. Clinical data is never cached on disk.
 */
export const api = createRoselaClient({
	baseUrl: apiBaseUrl,
	native: true,
	tokenStore: { get: () => tokens, set: saveTokens },
	getDeviceId: () => deviceId
});
