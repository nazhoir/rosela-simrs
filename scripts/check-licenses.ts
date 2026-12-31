// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Licence boundary check (CI):
 *  1. Every Cargo.toml and package.json declares an SPDX licence.
 *  2. Apache-2.0 packages never depend, directly or transitively, on an
 *     AGPL package of this repository (Rust and TypeScript).
 *  3. Every source file carries an SPDX-License-Identifier header that
 *     matches its package's licence.
 */
import { $ } from 'bun';
import { Glob } from 'bun';
import { dirname, join, relative } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const problems: string[] = [];
const ALLOWED = new Set(['AGPL-3.0-or-later', 'Apache-2.0']);

// ---------- Rust
type Pkg = {
	name: string;
	license?: string;
	manifest_path: string;
	dependencies: { name: string; path?: string; kind: string | null }[];
};
const meta = JSON.parse(
	await $`cargo metadata --format-version 1 --no-deps --offline`.cwd(root).text()
) as { packages: Pkg[] };
const rust = new Map(meta.packages.map((p) => [p.name, p]));
for (const p of rust.values()) {
	if (!p.license || !ALLOWED.has(p.license))
		problems.push(
			`${p.name}: licence must be AGPL-3.0-or-later or Apache-2.0 (found ${p.license ?? 'none'})`
		);
}
function rustClosure(name: string, seen = new Set<string>()): Set<string> {
	for (const d of rust.get(name)?.dependencies ?? []) {
		// Dev-dependencies are not distributed with the library.
		if (d.kind === 'dev' || !rust.has(d.name) || seen.has(d.name)) continue;
		seen.add(d.name);
		rustClosure(d.name, seen);
	}
	return seen;
}
for (const p of rust.values()) {
	if (p.license !== 'Apache-2.0') continue;
	for (const dep of rustClosure(p.name)) {
		if (rust.get(dep)?.license !== 'Apache-2.0')
			problems.push(`${p.name} (Apache-2.0) depends on ${dep} (${rust.get(dep)?.license})`);
	}
}

// ---------- TypeScript
type Js = { name: string; license?: string; dir: string; deps: string[] };
const js = new Map<string, Js>();
for await (const file of new Glob('{apps,packages}/*/package.json').scan(root)) {
	const pkg = await Bun.file(join(root, file)).json();
	js.set(pkg.name, {
		name: pkg.name,
		license: pkg.license,
		dir: dirname(file),
		deps: [...Object.keys(pkg.dependencies ?? {}), ...Object.keys(pkg.peerDependencies ?? {})]
	});
}
for (const p of js.values()) {
	if (!p.license || !ALLOWED.has(p.license))
		problems.push(`${p.name}: package.json licence must be AGPL-3.0-or-later or Apache-2.0`);
}
function jsClosure(name: string, seen = new Set<string>()): Set<string> {
	for (const d of js.get(name)?.deps ?? []) {
		if (!js.has(d) || seen.has(d)) continue;
		seen.add(d);
		jsClosure(d, seen);
	}
	return seen;
}
for (const p of js.values()) {
	if (p.license !== 'Apache-2.0') continue;
	for (const dep of jsClosure(p.name)) {
		if (js.get(dep)?.license !== 'Apache-2.0')
			problems.push(`${p.name} (Apache-2.0) depends on ${dep} (${js.get(dep)?.license})`);
	}
}

// ---------- SPDX headers
const dirLicense: [string, string][] = [
	...[...rust.values()].map(
		(p) => [relative(root, dirname(p.manifest_path)), p.license ?? ''] as [string, string]
	),
	...[...js.values()].map((p) => [p.dir, p.license ?? ''] as [string, string])
].sort((a, b) => b[0].length - a[0].length);
// shadcn-svelte components, copied by its CLI, keep their MIT licence (see NOTICE).
const vendored = /^packages\/ui\/src\/(components\/ui|hooks)\//;
const licenseFor = (file: string) =>
	vendored.test(file)
		? 'MIT'
		: (dirLicense.find(([d]) => d && file.startsWith(`${d}/`))?.[1] ?? 'AGPL-3.0-or-later');
// resources/postgres: PostgreSQL's own files, fetched for the desktop build.
const ignored =
	/(^|\/)(node_modules|target|build|build-static|dist|\.svelte-kit|\.expo|gen|resources\/postgres)\//;
for await (const file of new Glob('**/*.{rs,ts,tsx,svelte,sql,js}').scan({
	cwd: root,
	dot: false
})) {
	if (ignored.test(file) || (file.endsWith('.d.ts') && file.includes('.svelte-kit'))) continue;
	if (file.endsWith('expo-env.d.ts')) continue;
	const head = (await Bun.file(join(root, file)).text()).slice(0, 300);
	const m = head.match(/SPDX-License-Identifier: ([A-Za-z0-9.+-]+)/);
	const expected = licenseFor(file);
	if (!m) problems.push(`${file}: missing SPDX-License-Identifier header (${expected})`);
	else if (m[1] !== expected)
		problems.push(`${file}: header says ${m[1]}, package licence is ${expected}`);
}

if (problems.length) {
	console.error(`Licence check failed:\n- ${problems.join('\n- ')}`);
	process.exit(1);
}
console.log(`Licence check passed (${rust.size} crates, ${js.size} packages).`);
