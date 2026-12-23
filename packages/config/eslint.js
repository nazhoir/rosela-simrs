// SPDX-License-Identifier: AGPL-3.0-or-later
// Shared ESLint flat config for TypeScript and Svelte packages.
import js from '@eslint/js';
import svelte from 'eslint-plugin-svelte';
import globals from 'globals';
import ts from 'typescript-eslint';

/** @param {{ svelte?: boolean, tsconfigRootDir?: string }} [options] */
export function config(options = {}) {
	const base = [
		js.configs.recommended,
		...ts.configs.recommended,
		{
			languageOptions: { globals: { ...globals.browser, ...globals.node } },
			rules: {
				'@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_' }],
				// Shared packages must stay framework-free (see docs/architecture.md).
				'no-restricted-imports': 'off'
			}
		},
		{ ignores: ['build/', 'build-static/', '.svelte-kit/', 'dist/', 'src-tauri/target/'] }
	];
	if (!options.svelte) return base;
	return [
		...base,
		...svelte.configs.recommended,
		{
			files: ['**/*.svelte', '**/*.svelte.ts'],
			languageOptions: {
				parserOptions: { projectService: true, extraFileExtensions: ['.svelte'], parser: ts.parser }
			}
		}
	];
}

/** Rules for packages shared with the Expo app: plain TypeScript only. */
export const sharedPackageRules = {
	rules: {
		'no-restricted-imports': [
			'error',
			{
				patterns: [
					{
						group: ['svelte', 'svelte/*', '@sveltejs/*'],
						message: 'Shared packages must not import Svelte.'
					},
					{
						group: ['react', 'react-native', 'react/*'],
						message: 'Shared packages must not import React.'
					}
				]
			}
		],
		'no-restricted-globals': ['error', 'window', 'document', 'localStorage', 'sessionStorage']
	}
};
