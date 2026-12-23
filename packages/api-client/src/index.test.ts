// SPDX-License-Identifier: Apache-2.0
import { expect, test } from 'bun:test';
import { createRoselaClient, tokensFromLogin, type NativeTokens } from './index';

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

function memoryStore(initial: NativeTokens | null) {
	let tokens = initial;
	return {
		get: () => tokens,
		set: (t: NativeTokens | null) => {
			tokens = t;
		}
	};
}

const json = (body: unknown, status = 200) =>
	new Response(JSON.stringify(body), { status, headers: { 'content-type': 'application/json' } });

test('native clients refresh shortly before the access token expires', async () => {
	const calls: string[] = [];
	const fakeFetch = (async (input: Request) => {
		const path = new URL(input.url).pathname;
		calls.push(`${path} ${input.headers.get('authorization') ?? ''}`);
		if (path === '/api/v1/auth/refresh') {
			expect(await input.json()).toEqual({ refresh_token: 'r1' });
			return json({
				status: 'ok',
				csrf_token: 'c',
				access_token: 'a2',
				refresh_token: 'r2',
				expires_in: 900
			});
		}
		return json({});
	}) as unknown as typeof fetch;
	const store = memoryStore({
		accessToken: 'a1',
		refreshToken: 'r1',
		expiresAt: Date.now() + 10_000
	});
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		native: true,
		tokenStore: store,
		getDeviceId: () => 'device-1',
		fetch: fakeFetch
	});
	await api.GET('/api/v1/auth/me');
	expect(calls).toEqual(['/api/v1/auth/refresh ', '/api/v1/auth/me Bearer a2']);
	expect(store.get()?.refreshToken).toBe('r2');
});

test('a 401 triggers one refresh and the request is repeated', async () => {
	let meCalls = 0;
	let refreshCalls = 0;
	const fakeFetch = (async (input: Request) => {
		const path = new URL(input.url).pathname;
		if (path === '/api/v1/auth/refresh') {
			refreshCalls += 1;
			return json({
				status: 'ok',
				csrf_token: 'c',
				access_token: 'a2',
				refresh_token: 'r2',
				expires_in: 900
			});
		}
		meCalls += 1;
		return input.headers.get('authorization') === 'Bearer a2'
			? json({ username: 'admin' })
			: json({ error: { code: 'auth.session_invalid', message: '', params: {} } }, 401);
	}) as unknown as typeof fetch;
	const store = memoryStore({
		accessToken: 'a1',
		refreshToken: 'r1',
		expiresAt: Date.now() + 600_000
	});
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		native: true,
		tokenStore: store,
		fetch: fakeFetch
	});
	const [one, two] = await Promise.all([api.GET('/api/v1/auth/me'), api.GET('/api/v1/auth/me')]);
	expect(one.data?.username).toBe('admin');
	expect(two.data?.username).toBe('admin');
	expect(refreshCalls).toBe(1);
	expect(meCalls).toBe(4);
});

test('a refused refresh signs the client out', async () => {
	const fakeFetch = (async (input: Request) =>
		new URL(input.url).pathname === '/api/v1/auth/refresh'
			? json({ error: { code: 'auth.session_invalid', message: '', params: {} } }, 401)
			: json(
					{ error: { code: 'auth.session_invalid', message: '', params: {} } },
					401
				)) as unknown as typeof fetch;
	const store = memoryStore({
		accessToken: 'a1',
		refreshToken: 'r1',
		expiresAt: Date.now() + 600_000
	});
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		native: true,
		tokenStore: store,
		fetch: fakeFetch
	});
	const res = await api.GET('/api/v1/auth/me');
	expect(res.response.status).toBe(401);
	expect(store.get()).toBeNull();
});

test('tokensFromLogin turns a login response into stored tokens', () => {
	expect(
		tokensFromLogin(
			{ status: 'ok', csrf_token: 'c', access_token: 'a', refresh_token: 'r', expires_in: 900 },
			1000
		)
	).toEqual({ accessToken: 'a', refreshToken: 'r', expiresAt: 901_000 });
	expect(tokensFromLogin({ status: 'ok', csrf_token: 'c' })).toBeNull();
});

test('unsafe requests get an Idempotency-Key and are repeated once after a dropped connection', async () => {
	const seen: Request[] = [];
	let drop = true;
	const fakeFetch = (async (input: Request) => {
		seen.push(input);
		if (drop && input.method === 'POST') {
			drop = false;
			throw new TypeError('network connection lost');
		}
		return new Response('{"id":"u1"}', {
			status: 201,
			headers: { 'content-type': 'application/json' }
		});
	}) as unknown as typeof fetch;
	const api = createRoselaClient({
		baseUrl: 'http://api.test',
		getCsrfToken: () => 'csrf-1',
		fetch: fakeFetch
	});
	const facility = '00000000-0000-0000-0000-000000000001';
	const res = await api.POST('/api/v1/facilities/{facility_id}/units', {
		params: { path: { facility_id: facility } },
		body: { code: 'POLI-GIGI', name: 'Poli Gigi', kind: 'outpatient' }
	});
	expect(res.response.status).toBe(201);
	expect(seen).toHaveLength(2);
	const key = seen[0]?.headers.get('idempotency-key');
	expect(key).toMatch(/^[0-9a-f-]{36}$/);
	expect(seen[1]?.headers.get('idempotency-key')).toBe(key);

	// Reads and sign-in requests get no key.
	await api.GET('/api/v1/facilities');
	await api.POST('/api/v1/auth/logout');
	expect(seen[2]?.headers.get('idempotency-key')).toBeNull();
	expect(seen[3]?.headers.get('idempotency-key')).toBeNull();
});
