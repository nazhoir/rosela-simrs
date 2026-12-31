// SPDX-License-Identifier: AGPL-3.0-or-later
// Run after `bunx shadcn-svelte@latest add <name>` in this package: turns
// the CLI's `@rosela/ui/...` imports into relative ones (the apps import
// this package's source) and gives every new file its MIT header.
import { Glob } from 'bun';
import { dirname, join, relative } from 'node:path';

const src = new URL('../src/', import.meta.url).pathname;
const header = {
	ts: '// SPDX-License-Identifier: MIT\n// From shadcn-svelte (https://shadcn-svelte.com), MIT licence: see NOTICE.\n',
	svelte:
		'<!-- SPDX-License-Identifier: MIT -->\n<!-- From shadcn-svelte (https://shadcn-svelte.com), MIT licence: see NOTICE. -->\n'
};

let changed = 0;
for await (const file of new Glob('{components/ui,hooks}/**/*.{ts,svelte}').scan(src)) {
	const path = join(src, file);
	const before = await Bun.file(path).text();
	let text = before.replace(/from (['"])@rosela\/ui\/([^'"]+)\1/g, (_, quote, target) => {
		let rel = relative(dirname(path), join(src, target));
		if (!rel.startsWith('.')) rel = `./${rel}`;
		return `from ${quote}${rel}${quote}`;
	});
	if (!text.slice(0, 200).includes('SPDX-License-Identifier'))
		text = (file.endsWith('.svelte') ? header.svelte : header.ts) + text;
	if (text !== before) {
		await Bun.write(path, text);
		changed++;
	}
}
console.log(`${changed} file(s) updated.`);
