// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Browser side of passkeys. The API sends WebAuthn options as JSON with
 * binary values in base64url; the browser API wants ArrayBuffers, and the
 * API wants the answer back as JSON again.
 */

type Json = Record<string, unknown>;

function toBuffer(value: string): ArrayBuffer {
	const base64 = value.replace(/-/g, '+').replace(/_/g, '/');
	const padded = base64 + '='.repeat((4 - (base64.length % 4)) % 4);
	const bytes = Uint8Array.from(atob(padded), (c) => c.charCodeAt(0));
	return bytes.buffer;
}

function toBase64Url(buffer: ArrayBuffer | null): string | null {
	if (!buffer) return null;
	let binary = '';
	for (const b of new Uint8Array(buffer)) binary += String.fromCharCode(b);
	return btoa(binary).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
}

function withBufferIds(list: unknown): PublicKeyCredentialDescriptor[] | undefined {
	if (!Array.isArray(list)) return undefined;
	return list.map((c: Json) => ({
		...c,
		id: toBuffer(c.id as string)
	})) as PublicKeyCredentialDescriptor[];
}

/** True when this browser can use passkeys at all. */
export function passkeysSupported(): boolean {
	return typeof window !== 'undefined' && typeof window.PublicKeyCredential === 'function';
}

/** Creates a passkey from the API's registration options. */
export async function createPasskey(options: unknown): Promise<Json> {
	const pk = (options as { publicKey: Json }).publicKey;
	const user = pk.user as Json;
	const credential = (await navigator.credentials.create({
		publicKey: {
			...(pk as unknown as PublicKeyCredentialCreationOptions),
			challenge: toBuffer(pk.challenge as string),
			user: {
				...(user as unknown as PublicKeyCredentialUserEntity),
				id: toBuffer(user.id as string)
			},
			excludeCredentials: withBufferIds(pk.excludeCredentials)
		}
	})) as PublicKeyCredential | null;
	if (!credential) throw new Error('no credential');
	const response = credential.response as AuthenticatorAttestationResponse;
	return {
		id: credential.id,
		rawId: toBase64Url(credential.rawId),
		type: credential.type,
		response: {
			attestationObject: toBase64Url(response.attestationObject),
			clientDataJSON: toBase64Url(response.clientDataJSON),
			transports: response.getTransports?.() ?? []
		},
		extensions: credential.getClientExtensionResults()
	};
}

/** Signs the API's sign-in challenge with one of the user's passkeys. */
export async function usePasskey(options: unknown): Promise<Json> {
	const pk = (options as { publicKey: Json }).publicKey;
	const credential = (await navigator.credentials.get({
		publicKey: {
			...(pk as unknown as PublicKeyCredentialRequestOptions),
			challenge: toBuffer(pk.challenge as string),
			allowCredentials: withBufferIds(pk.allowCredentials)
		}
	})) as PublicKeyCredential | null;
	if (!credential) throw new Error('no credential');
	const response = credential.response as AuthenticatorAssertionResponse;
	return {
		id: credential.id,
		rawId: toBase64Url(credential.rawId),
		type: credential.type,
		response: {
			authenticatorData: toBase64Url(response.authenticatorData),
			clientDataJSON: toBase64Url(response.clientDataJSON),
			signature: toBase64Url(response.signature),
			userHandle: toBase64Url(response.userHandle)
		},
		extensions: credential.getClientExtensionResults()
	};
}
