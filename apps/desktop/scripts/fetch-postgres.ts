// SPDX-License-Identifier: AGPL-3.0-or-later
// Downloads the PostgreSQL build that the desktop app's single-PC mode runs
// and puts it in src-tauri/resources/postgres (bin/, lib/, share/), before
// `tauri build`. The builds are the relocatable ones of the zonky
// embedded-postgres project (Apache-2.0 packaging of PostgreSQL, which is
// under the PostgreSQL licence), from Maven Central, checked against the
// SHA-256 sums pinned below.
//
//   bun run fetch-postgres                       # for this computer
//   bun run fetch-postgres --target aarch64-apple-darwin
//
// Needs `tar` with xz support (Git Bash on Windows, as on GitHub's runners).
import { createHash } from 'node:crypto';
import { readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { inflateRawSync } from 'node:zlib';

const VERSION = '17.12.0';

/** Rust target triple to the zonky artifact and the jar's SHA-256. */
const BUILDS: Record<string, { artifact: string; sha256: string }> = {
	'x86_64-unknown-linux-gnu': {
		artifact: 'linux-amd64',
		sha256: '7a8951dc117490f2d4161600836c8b1055306aff86e0a472aad55457651e5cbd'
	},
	'aarch64-unknown-linux-gnu': {
		artifact: 'linux-arm64v8',
		sha256: 'b1b880df7027b711852b6fb64d8ceb4d149e1d02bc5fc7665b6af881c64d0fdc'
	},
	'x86_64-apple-darwin': {
		artifact: 'darwin-amd64',
		sha256: 'aa639f96ffc1358a6191364835d93a8739289cee01d95ff1eab54ffe365625a8'
	},
	'aarch64-apple-darwin': {
		artifact: 'darwin-arm64v8',
		sha256: '31fcf0b329fa909e050c1bc615bdb0fd6180add1043c2612f5acd5a086449c0b'
	},
	'x86_64-pc-windows-msvc': {
		artifact: 'windows-amd64',
		sha256: 'bebadbe868ed53adb1c12033a381e41005915205ea9fedaa2349f5467fa7016b'
	}
};

function hostTarget(): string {
	const arch = process.arch === 'arm64' ? 'aarch64' : process.arch === 'x64' ? 'x86_64' : '';
	const os =
		process.platform === 'linux'
			? 'unknown-linux-gnu'
			: process.platform === 'darwin'
				? 'apple-darwin'
				: process.platform === 'win32'
					? 'pc-windows-msvc'
					: '';
	return `${arch}-${os}`;
}

function argument(name: string): string | undefined {
	const i = process.argv.indexOf(name);
	return i >= 0 ? process.argv[i + 1] : undefined;
}

const target = argument('--target') ?? process.env.TAURI_ENV_TARGET_TRIPLE ?? hostTarget();
const build = BUILDS[target];
if (!build) {
	console.error(`No bundled PostgreSQL for ${target}. Known: ${Object.keys(BUILDS).join(', ')}`);
	process.exit(1);
}

const dest = resolve(import.meta.dir, '../src-tauri/resources/postgres');
const marker = join(dest, 'VERSION');
const label = `${VERSION} ${target}`;
try {
	if ((await Bun.file(marker).text()).trim() === label) {
		console.log(`PostgreSQL ${label} is already in place.`);
		process.exit(0);
	}
} catch {
	// Not fetched yet.
}

const name = `embedded-postgres-binaries-${build.artifact}`;
const url = `https://repo1.maven.org/maven2/io/zonky/test/postgres/${name}/${VERSION}/${name}-${VERSION}.jar`;

async function download(): Promise<Uint8Array> {
	// Maven Central may answer a rate limit with a short text body: retry.
	for (let attempt = 1; attempt <= 5; attempt++) {
		const res = await fetch(url);
		if (res.ok) {
			const bytes = new Uint8Array(await res.arrayBuffer());
			const sum = createHash('sha256').update(bytes).digest('hex');
			if (sum === build.sha256) return bytes;
			console.warn(`Checksum mismatch (attempt ${attempt}): got ${sum}`);
		} else {
			console.warn(`Download failed (attempt ${attempt}): HTTP ${res.status}`);
		}
		await Bun.sleep(attempt * 5000);
	}
	throw new Error(`could not download ${url}`);
}

/** The one .txz entry of the jar (a zip), from its central directory. */
function txzFromJar(jar: Uint8Array): Uint8Array {
	const view = new DataView(jar.buffer, jar.byteOffset, jar.byteLength);
	let eocd = -1;
	for (let i = jar.length - 22; i >= Math.max(0, jar.length - 65_557); i--) {
		if (view.getUint32(i, true) === 0x06054b50) {
			eocd = i;
			break;
		}
	}
	if (eocd < 0) throw new Error('not a jar: no end of central directory');
	const entries = view.getUint16(eocd + 10, true);
	let at = view.getUint32(eocd + 16, true);
	for (let n = 0; n < entries; n++) {
		if (view.getUint32(at, true) !== 0x02014b50) throw new Error('bad central directory');
		const method = view.getUint16(at + 10, true);
		const size = view.getUint32(at + 20, true);
		const nameLen = view.getUint16(at + 28, true);
		const extraLen = view.getUint16(at + 30, true);
		const commentLen = view.getUint16(at + 32, true);
		const local = view.getUint32(at + 42, true);
		const fileName = new TextDecoder().decode(jar.subarray(at + 46, at + 46 + nameLen));
		if (fileName.endsWith('.txz')) {
			const start =
				local + 30 + view.getUint16(local + 26, true) + view.getUint16(local + 28, true);
			const data = jar.subarray(start, start + size);
			if (method === 0) return data;
			if (method === 8) return inflateRawSync(data);
			throw new Error(`unsupported zip method ${method}`);
		}
		at += 46 + nameLen + extraLen + commentLen;
	}
	throw new Error('no PostgreSQL archive in the jar');
}

/**
 * Development headers, static libraries and the unversioned library names
 * (libicudata.dylib next to libicudata.68.dylib; nothing loads those) are
 * not needed at run time. On macOS the archive holds them as full copies.
 *
 * PL/Perl, PL/Python and PL/Tcl (and their transforms) are dropped too: they
 * need a system libperl, libpython or libtcl that the app does not ship, so
 * they could never load, and linuxdeploy stops the AppImage build on their
 * missing dependencies. Rosela uses only PL/pgSQL.
 */
function prune(dir: string) {
	rmSync(join(dir, 'include'), { recursive: true, force: true });
	for (const entry of readdirSync(join(dir, 'lib'))) {
		if (/^lib[^.]+\.(dylib|so)$/.test(entry)) rmSync(join(dir, 'lib', entry), { force: true });
	}
	const otherLanguages = /pl(perl|python|tcl)/i;
	const walk = (d: string) => {
		for (const entry of readdirSync(d)) {
			const p = join(d, entry);
			if (statSync(p).isDirectory()) walk(p);
			else if (entry.endsWith('.a') || otherLanguages.test(entry)) rmSync(p);
		}
	};
	walk(join(dir, 'lib'));
	walk(join(dir, 'share'));
}

console.log(`Downloading PostgreSQL ${label}`);
const txz = txzFromJar(await download());
for (const entry of readdirSync(dest)) {
	if (entry !== 'README.md') rmSync(join(dest, entry), { recursive: true, force: true });
}
// The archive is written into the destination and tar runs there with
// relative names only. GNU tar from Git Bash (the Windows runners) misreads
// absolute Windows paths: `C:\...` after -f as a remote host, and a path
// after -C gets mangled. bsdtar on macOS has no --force-local, so relative
// names are what works for every tar.
const archiveName = 'postgres.txz';
writeFileSync(join(dest, archiveName), txz);
const tar = Bun.spawnSync(['tar', '-xJf', archiveName], {
	cwd: dest,
	stdio: ['ignore', 'inherit', 'inherit']
});
rmSync(join(dest, archiveName), { force: true });
if (tar.exitCode !== 0) {
	console.error('Unpacking failed: tar with xz support is needed (Git Bash on Windows).');
	process.exit(1);
}
prune(dest);
writeFileSync(marker, `${label}\n`);
console.log(`PostgreSQL ${label} is in ${dest}`);
