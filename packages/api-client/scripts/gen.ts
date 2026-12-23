// SPDX-License-Identifier: Apache-2.0
// Generates src/schema.d.ts from openapi/openapi.json with openapi-typescript.
// With --check, fails when the committed file differs (used by CI).
import openapiTS, { astToString } from 'openapi-typescript';

const root = new URL('../../../', import.meta.url);
const spec = new URL('openapi/openapi.json', root);
const out = new URL('../src/schema.d.ts', import.meta.url);

const ast = await openapiTS(spec, { alphabetize: true });
const header =
	'// SPDX-License-Identifier: Apache-2.0\n// Generated from openapi/openapi.json by scripts/gen.ts. Do not edit.\n\n';
const text = header + astToString(ast);

if (process.argv.includes('--check')) {
	const current = await Bun.file(out)
		.text()
		.catch(() => '');
	if (current !== text) {
		console.error('src/schema.d.ts is out of date: run `bun run gen:api`.');
		process.exit(1);
	}
} else {
	await Bun.write(out, text);
	console.log(`wrote ${out.pathname}`);
}
