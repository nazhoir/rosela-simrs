// SPDX-License-Identifier: AGPL-3.0-or-later
// Every error code used in the Rust code must have Indonesian text in
// packages/i18n (codes look like `module.snake_case`).
import { Glob } from 'bun';
import { join } from 'node:path';
import { messages } from '../packages/i18n/src/messages.id';

const root = new URL('..', import.meta.url).pathname;
const used = new Set<string>();
// Only strings in error positions: AppError constructors, `invalid(field, code)`,
// `code: "..."` fields and `=> "..."` arms of code() mappings.
const pattern =
	/(?:(?:Unauthenticated|NotFound|Conflict)\(|invalid\("[a-z_]+", |code: |=> )"([a-z]+\.[a-z_]+)"/g;
for await (const file of new Glob('crates/{app,api,domain,auth}/src/**/*.rs').scan(root)) {
	for (const m of (await Bun.file(join(root, file)).text()).matchAll(pattern)) used.add(m[1]!);
}
// The update agent's reasons travel inside `system.update_refused`.
const agent = await Bun.file(join(root, 'crates/release/src/agent.rs')).text();
for (const m of agent.matchAll(/pub const [A-Z_]+: &str = "([a-z_]+)"/g))
	used.add(`system.update.reason.${m[1]}`);
const missing = [...used].filter((c) => !(c in messages)).sort();
if (missing.length) {
	console.error(`Missing Indonesian text in packages/i18n for:\n- ${missing.join('\n- ')}`);
	process.exit(1);
}
console.log(`i18n check passed (${used.size} error codes).`);
