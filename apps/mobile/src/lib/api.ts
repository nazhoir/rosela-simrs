// SPDX-License-Identifier: AGPL-3.0-or-later
import { createRoselaClient } from '@rosela/api-client';
import Constants from 'expo-constants';
import * as SecureStore from 'expo-secure-store';

const TOKEN_KEY = 'rosela.session';

/** The hospital's API origin: EXPO_PUBLIC_ROSELA_API_URL or app.json `extra.apiBaseUrl`. */
export const apiBaseUrl: string =
	process.env.EXPO_PUBLIC_ROSELA_API_URL ??
	(Constants.expoConfig?.extra?.apiBaseUrl as string | undefined) ??
	'';

let token: string | null = null;

/** Loads the session token from the device's secure storage. */
export async function loadToken(): Promise<string | null> {
	token = await SecureStore.getItemAsync(TOKEN_KEY);
	return token;
}

export async function saveToken(value: string | null): Promise<void> {
	token = value;
	if (value) await SecureStore.setItemAsync(TOKEN_KEY, value);
	else await SecureStore.deleteItemAsync(TOKEN_KEY);
}

/** Native client: bearer token, no cookies. Clinical data is never cached on disk. */
export const api = createRoselaClient({ baseUrl: apiBaseUrl, native: true, getToken: () => token });
