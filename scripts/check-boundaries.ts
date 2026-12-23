// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Layer rules from the architecture document (CI):
 *  - rosela-domain depends on no other Rosela crate.
 *  - Only rosela-app (and tools/tests) may use rosela-db; rosela-api never
 *    calls repositories directly in handlers.
 *  - Frontend apps import only from packages/*, never from another app.
 *  - Shared packages (api-client, forms, i18n, tokens) import no UI framework.
 */
import { $, Glob } from 'bun';
import { join } from 'node:path';

const root = new URL('..', import.meta.url).pathname;
const problems: string[] = [];

type Pkg = { name: string; dependencies: { name: string; kind: string | null }[] };
const meta = JSON.parse(
	await $`cargo metadata --format-version 1 --no-deps --offline`.cwd(root).text()
) as { packages: Pkg[] };
const deps = (name: string) =>
	(meta.packages.find((p) => p.name === name)?.dependencies ?? [])
		.filter((d) => d.kind !== 'dev' && d.name.startsWith('rosela-'))
		.map((d) => d.name);

if (deps('rosela-domain').length)
	problems.push(`rosela-domain must not depend on ${deps('rosela-domain').join(', ')}`);
for (const crate of [
	'rosela-domain',
	'rosela-auth',
	'rosela-audit',
	'rosela-telemetry',
	'rosela-terminology'
]) {
	if (
		deps(crate).some((d) =>
			['rosela-db', 'rosela-api', 'rosela-integrations', 'rosela-app'].includes(d)
		)
	)
		problems.push(`${crate} must not depend on db, api, app or integrations`);
}
for await (const file of new Glob('crates/api/src/routes/**/*.rs').scan(root)) {
	const text = await Bun.file(join(root, file)).text();
	if (/rosela_db::|sqlx::/.test(text))
		problems.push(`${file}: HTTP handlers must call use cases, not the database`);
}

const shared = ['api-client', 'forms', 'i18n', 'tokens'];
for await (const file of new Glob('{apps,packages}/*/src/**/*.{ts,tsx,svelte}').scan(root)) {
	const text = await Bun.file(join(root, file)).text();
	const [, kind, name] = file.split('/');
	for (const m of text.matchAll(/from\s+['"]([^'"]+)['"]/g)) {
		const spec = m[1]!;
		if (kind === 'apps' && /^(\.\.\/){2,}(apps\/|\.\.\/apps)/.test(spec))
			problems.push(`${file}: imports another app (${spec})`);
		if (
			kind === 'apps' &&
			spec.startsWith('@rosela/') &&
			['web', 'kiosk', 'mobile', 'desktop'].includes(spec.slice(8).split('/')[0]!)
		)
			problems.push(`${file}: imports another app (${spec})`);
		if (
			kind === 'packages' &&
			shared.includes(name!) &&
			/^(svelte|react|react-native|@sveltejs)(\/|$)/.test(spec)
		)
			problems.push(`${file}: shared package imports a UI framework (${spec})`);
	}
}

if (problems.length) {
	console.error(`Boundary check failed:\n- ${problems.join('\n- ')}`);
	process.exit(1);
}
console.log('Boundary check passed.');
