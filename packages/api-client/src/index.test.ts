// SPDX-License-Identifier: Apache-2.0
import { expect, test } from 'bun:test';
import { createRoselaClient } from './index';

test('browser clients send the CSRF token on unsafe requests only', async () => {
	const seen: Request[] = [];
	const fakeFetch = (async (input: Request) => {
		seen.push(input);
		return new Response('{"items":[]}', { headers: { 'content-type': 'application/json' } });
	}) as unknown as typeof fetch;
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		getCsrfToken: () => 'csrf-1',
		fetch: fakeFetch
	});
	await api.GET('/api/v1/facilities');
	await api.POST('/api/v1/auth/logout');
	expect(seen[0]?.headers.get('x-csrf-token')).toBeNull();
	expect(seen[1]?.headers.get('x-csrf-token')).toBe('csrf-1');
});

test('native clients send a bearer token', async () => {
	let seen: Request | undefined;
	const fakeFetch = (async (input: Request) => {
		seen = input;
		return new Response('{}', { headers: { 'content-type': 'application/json' } });
	}) as unknown as typeof fetch;
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		native: true,
		getToken: () => 'tok',
		fetch: fakeFetch
	});
	await api.GET('/api/v1/auth/me');
	expect(seen?.headers.get('authorization')).toBe('Bearer tok');
	expect(seen?.headers.get('x-rosela-client')).toBe('native');
});
