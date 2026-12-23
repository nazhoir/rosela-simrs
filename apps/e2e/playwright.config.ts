// SPDX-License-Identifier: AGPL-3.0-or-later
// End-to-end tests of the web app against a real API, PostgreSQL and Redis.
// The tests start from an empty installation (they run the setup wizard),
// so point E2E_DATABASE_URL at a throwaway database:
//   createdb rosela_e2e && sqlx migrate run --database-url postgres://.../rosela_e2e
//   E2E_DATABASE_URL=postgres://rosela:rosela@localhost/rosela_e2e bun run --cwd apps/e2e e2e
import { defineConfig, devices } from '@playwright/test';
import { randomBytes } from 'node:crypto';

const database =
	process.env.E2E_DATABASE_URL ?? 'postgres://rosela:rosela@localhost:5432/rosela_e2e';
export const SETUP_TOKEN = 'e2e-setup-token';

export default defineConfig({
	testDir: 'tests',
	// One installation, one admin: the tests build on each other in order.
	workers: 1,
	fullyParallel: false,
	retries: process.env.CI ? 1 : 0,
	reporter: process.env.CI ? [['github'], ['html', { open: 'never' }]] : 'list',
	use: {
		baseURL: 'http://localhost:5173',
		locale: 'id-ID',
		timezoneId: 'Asia/Jakarta',
		trace: 'retain-on-failure'
	},
	projects: [{ name: 'chromium', use: { ...devices['Desktop Chrome'] } }],
	webServer: [
		{
			command: 'cargo run -q -p rosela-api -- serve',
			cwd: '../..',
			url: 'http://localhost:8080/api/v1/health',
			timeout: 600_000,
			reuseExistingServer: !process.env.CI,
			env: {
				ROSELA__DATABASE__URL: database,
				ROSELA__REDIS__URL: process.env.E2E_REDIS_URL ?? 'redis://127.0.0.1:6379',
				ROSELA__REDIS__KEY_PREFIX: `e2e:${Date.now()}:`,
				ROSELA__SECURITY__DATA_KEY: randomBytes(32).toString('base64'),
				ROSELA__SECURITY__SETUP_TOKEN: SETUP_TOKEN,
				ROSELA__SECURITY__COOKIE_SECURE: 'false',
				ROSELA__PASSKEY__RP_ID: 'localhost',
				ROSELA__PASSKEY__ORIGIN: 'http://localhost:5173',
				RUST_LOG: 'warn'
			}
		},
		{
			command: 'bun run dev',
			cwd: '../web',
			url: 'http://localhost:5173/login',
			timeout: 120_000,
			reuseExistingServer: !process.env.CI
		}
	]
});
