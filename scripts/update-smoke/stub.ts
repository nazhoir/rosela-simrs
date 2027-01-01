// SPDX-License-Identifier: AGPL-3.0-or-later
// Stands in for the API, roselactl and the web app in the update test, so
// that it needs no full build: the same commands and answers, as far as an
// update looks at them. Its "migrations" are one table per version.
import { SQL } from 'bun';

const version = process.env.STUB_VERSION!;
const broken = process.env.STUB_BROKEN === '1';
const versions = process.env.STUB_MIGRATIONS!.split(' ');

async function migrate(dryRun: boolean) {
	const sql = new SQL(process.env.ROSELA__DATABASE__MIGRATION_URL!, { max: 1 });
	await sql`CREATE TABLE IF NOT EXISTS _sqlx_migrations (version bigint PRIMARY KEY, success boolean NOT NULL)`;
	const done = new Set(
		(await sql`SELECT version FROM _sqlx_migrations`).map((r: { version: string }) =>
			String(r.version)
		)
	);
	for (const v of versions.filter((v) => !done.has(v))) {
		console.log(`pending: ${v}`);
		if (dryRun) continue;
		await sql.unsafe(`CREATE TABLE migration_${v} (id int)`);
		await sql`INSERT INTO _sqlx_migrations VALUES (${v}, true)`;
	}
	await sql.end();
}

function serve(port: number, body: () => Response) {
	Bun.serve({ port, hostname: '0.0.0.0', fetch: body });
	process.on('SIGTERM', () => process.exit(0));
}

const [program, command, ...rest] = process.argv.slice(2);
if (program === 'web') serve(3000, () => new Response('ok'));
else if (program === 'roselactl' && command === 'upgrade')
	await migrate(rest.includes('--dry-run'));
else if (command === 'migrate') await migrate(false);
else if (command === 'serve') {
	if (broken) throw new Error('this version does not start');
	serve(8080, () => Response.json({ status: 'ok', version }));
} else if (command === 'worker') serve(8081, () => new Response('ok'));
else throw new Error(`unknown command ${program} ${command}`);
