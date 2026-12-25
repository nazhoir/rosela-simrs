// SPDX-License-Identifier: AGPL-3.0-or-later
import adapterNode from '@sveltejs/adapter-node';
import adapterStatic from '@sveltejs/adapter-static';
import { sveltekit } from '@sveltejs/kit/vite';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vite';

// ROSELA_BUILD=static builds a single-page app for the Tauri desktop shell
// (build-static/). The default build runs on Bun with adapter-node.
const staticBuild = process.env.ROSELA_BUILD === 'static';

export default defineConfig({
	plugins: [
		tailwindcss(),
		sveltekit({
			compilerOptions: {
				runes: ({ filename }) =>
					filename.split(/[/\\]/).includes('node_modules') ? undefined : true
			},
			adapter: staticBuild
				? adapterStatic({ pages: 'build-static', assets: 'build-static', fallback: 'index.html' })
				: adapterNode({ out: 'build' })
		})
	],
	server: {
		// In development the API runs on :8080; same-origin keeps cookies simple.
		proxy: {
			'/api': {
				target: process.env.ROSELA_API_URL ?? 'http://localhost:8080',
				changeOrigin: false
			},
			'/fhir': {
				target: process.env.ROSELA_API_URL ?? 'http://localhost:8080',
				changeOrigin: false
			},
			'/.well-known/openid-configuration': {
				target: process.env.ROSELA_API_URL ?? 'http://localhost:8080',
				changeOrigin: false
			}
		}
	}
});
