// SPDX-License-Identifier: AGPL-3.0-or-later
// Rosela-SIMRS logo generator: "Kelopak berputar" (pinwheel roselle).
// Writes every logo, icon and splash file. See ../DESIGN.md.
// Usage: npm install && node generate.mjs <outdir>
import fs from 'node:fs';
import path from 'node:path';
import zlib from 'node:zlib';
import ClipperLib from 'clipper-lib';
import opentype from 'opentype.js';
import { Resvg } from '@resvg/resvg-js';

const here = path.dirname(new URL(import.meta.url).pathname);

export const W = {
	rosela: '#A3123F',
	roselaMalam: '#F0547F',
	merahTua: '#5C0A24',
	intiMalam: '#3A1621',
	sari: '#F2B233',
	daun: '#1D7A46',
	tinta: '#1F1416',
	tintaMalam: '#F5EEEF',
	kertas: '#FBF8F7',
	malam: '#141012',
	putih: '#FFFFFF',
	hitam: '#000000'
};

const S = 100; // clipper integer scale
const rad = (d) => ((d - 90) * Math.PI) / 180;
const pol = (r, d) => ({
	X: Math.round(256 * S + r * S * Math.cos(rad(d))),
	Y: Math.round(256 * S + r * S * Math.sin(rad(d)))
});
const bez = (p0, p1, p2, p3, t) => {
	const u = 1 - t;
	return {
		X: Math.round(
			u * u * u * p0.X + 3 * u * u * t * p1.X + 3 * u * t * t * p2.X + t * t * t * p3.X
		),
		Y: Math.round(u * u * u * p0.Y + 3 * u * u * t * p1.Y + 3 * u * t * t * p2.Y + t * t * t * p3.Y)
	};
};
const circle = (r, cx = 256, cy = 256, n = 180) =>
	Array.from({ length: n }, (_, i) => ({
		X: Math.round((cx + r * Math.cos((2 * Math.PI * i) / n)) * S),
		Y: Math.round((cy + r * Math.sin((2 * Math.PI * i) / n)) * S)
	}));

function offset(paths, d) {
	const co = new ClipperLib.ClipperOffset(2, 0.15 * S);
	co.AddPaths(paths, ClipperLib.JoinType.jtRound, ClipperLib.EndType.etClosedPolygon);
	const out = new ClipperLib.Paths();
	co.Execute(out, d * S);
	return out;
}
function diff(a, b) {
	const c = new ClipperLib.Clipper();
	c.AddPaths(a, ClipperLib.PolyType.ptSubject, true);
	c.AddPaths(b, ClipperLib.PolyType.ptClip, true);
	const out = new ClipperLib.Paths();
	c.Execute(
		ClipperLib.ClipType.ctDifference,
		out,
		ClipperLib.PolyFillType.pftNonZero,
		ClipperLib.PolyFillType.pftNonZero
	);
	return out;
}
const toD = (paths) =>
	paths
		.map((p) => {
			const q = ClipperLib.JS.Lighten(p, 0.06 * S);
			return (
				'M' + q.map((pt) => `${+(pt.X / S).toFixed(1)} ${+(pt.Y / S).toFixed(1)}`).join('L') + 'Z'
			);
		})
		.join('');

// geometry ---------------------------------------------------------------
const STD = { R: 170, tw: 42, gap: 15, round: 7, rCore: 46, coreGap: 16, dot: 15, dotOff: 13 };
const KECIL = { R: 170, tw: 42, gap: 26, round: 12, rCore: 56, coreGap: 22, dot: 21, dotOff: 15 };

export function geometry(g = STD) {
	const N = 5,
		steps = 48;
	const divider = (i) =>
		Array.from({ length: steps + 1 }, (_, k) => {
			const t = k / steps;
			return pol(g.R * t, i * 72 + g.tw * Math.pow(t, 0.75));
		});
	const petals = [];
	for (let i = 0; i < N; i++) {
		const a0 = i * 72 + g.tw,
			a1 = (i + 1) * 72 + g.tw;
		const p0 = pol(g.R, a0),
			p3 = pol(g.R, a1),
			c0 = pol(g.R * 1.36, a0 + 22),
			c1 = pol(g.R * 1.3, a1 - 16);
		const edge = Array.from({ length: 81 }, (_, k) => bez(p0, c0, c1, p3, k / 80));
		const poly = [
			...divider(i),
			...edge.slice(1),
			...divider(i + 1)
				.reverse()
				.slice(1)
		];
		let region = diff([poly], [circle(g.rCore + g.coreGap - g.gap / 2)]);
		region = offset(offset(region, -(g.gap / 2 + g.round)), g.round);
		petals.push(...region);
	}
	return { petals, g };
}
const GEO = { std: geometry(STD), kecil: geometry(KECIL) };

export function bbox(paths) {
	let x0 = 1e9,
		y0 = 1e9,
		x1 = -1e9,
		y1 = -1e9;
	for (const p of paths)
		for (const q of p) {
			x0 = Math.min(x0, q.X);
			y0 = Math.min(y0, q.Y);
			x1 = Math.max(x1, q.X);
			y1 = Math.max(y1, q.Y);
		}
	return { x0: x0 / S, y0: y0 / S, x1: x1 / S, y1: y1 / S };
}

// symbol body (in 512 space, centre 256,256)
// mode: 'warna' (petals, core, dot) | 'mono' (one colour, dot knocked out)
export function simbol({
	kelopak = W.rosela,
	inti = W.merahTua,
	sari = W.sari,
	mode = 'warna',
	ukuran = 'std',
	kelas = false
} = {}) {
	const { petals, g } = GEO[ukuran];
	const pd = toD(petals);
	const dx = 256 + g.dotOff,
		dy = 256 - g.dotOff;
	const cls = (c) => (kelas ? ` class="${c}"` : '');
	if (mode === 'mono') {
		const coreD = `M${256 - g.rCore} 256a${g.rCore} ${g.rCore} 0 1 0 ${2 * g.rCore} 0a${g.rCore} ${g.rCore} 0 1 0 ${-2 * g.rCore} 0Z`;
		const holeD = `M${dx - g.dot} ${dy}a${g.dot} ${g.dot} 0 1 1 ${2 * g.dot} 0a${g.dot} ${g.dot} 0 1 1 ${-2 * g.dot} 0Z`;
		return `<path${cls('p')} fill="${kelopak}" d="${pd}"/><path${cls('p')} fill="${kelopak}" fill-rule="evenodd" d="${coreD}${holeD}"/>`;
	}
	return `<path${cls('p')} fill="${kelopak}" d="${pd}"/><circle${cls('k')} cx="256" cy="256" r="${g.rCore}" fill="${inti}"/><circle${cls('s')} cx="${dx}" cy="${dy}" r="${g.dot}" fill="${sari}"/>`;
}
const BB = bbox(GEO.std.petals); // visual extent of the symbol

// wordmark ---------------------------------------------------------------
const load = (w) => {
	const b = fs.readFileSync(path.join(here, `fonts/PJS-${w}.ttf`));
	return opentype.parse(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));
};
const F = { bold: load('Bold'), semi: load('SemiBold') };
function teks(font, str, x, y, size, track = 0) {
	const gl = font.stringToGlyphs(str);
	let d = '',
		cx = x;
	const box = { x0: 1e9, y0: 1e9, x1: -1e9, y1: -1e9 };
	gl.forEach((gg, i) => {
		const p = gg.getPath(cx, y, size);
		d += p.toPathData(1);
		const b = p.getBoundingBox();
		if (b.x1 !== b.x2) {
			box.x0 = Math.min(box.x0, b.x1);
			box.x1 = Math.max(box.x1, b.x2);
			box.y0 = Math.min(box.y0, b.y1);
			box.y1 = Math.max(box.y1, b.y2);
		}
		const k = i < gl.length - 1 ? font.getKerningValue(gg, gl[i + 1]) : 0;
		cx += ((gg.advanceWidth + k) * size) / font.unitsPerEm + track * size;
	});
	return { d, box, adv: cx - x - track * size };
}

function wordmark(x, base, size, { tinta, aksen }, susun = false) {
	const a = teks(F.bold, 'Rosela', x, base, size, -0.015);
	if (!susun) {
		const b = teks(F.semi, 'SIMRS', x + a.adv + size * 0.16, base, size * 0.46, 0.05);
		return {
			body: `<path fill="${tinta}" d="${a.d}"/><path fill="${aksen}" d="${b.d}"/>`,
			box: { x0: a.box.x0, y0: a.box.y0, x1: b.box.x1, y1: Math.max(a.box.y1, b.box.y1) }
		};
	}
	return { a, size };
}

const tema = {
	terang: { kelopak: W.rosela, inti: W.merahTua, sari: W.sari, tinta: W.tinta, aksen: W.rosela },
	gelap: {
		kelopak: W.roselaMalam,
		inti: W.intiMalam,
		sari: W.sari,
		tinta: W.tintaMalam,
		aksen: W.roselaMalam
	},
	hitam: { mode: 'mono', kelopak: W.hitam, tinta: W.hitam, aksen: W.hitam },
	putih: { mode: 'mono', kelopak: W.putih, tinta: W.putih, aksen: W.putih }
};

const svgDoc = (vb, body, title, extra = '') =>
	`<svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}"><title>${title}</title>${extra}${body}</svg>\n`;
const vbOf = (b, pad) =>
	`${+(b.x0 - pad).toFixed(1)} ${+(b.y0 - pad).toFixed(1)} ${+(b.x1 - b.x0 + 2 * pad).toFixed(1)} ${+(b.y1 - b.y0 + 2 * pad).toFixed(1)}`;

export function svgSimbol(t) {
	const side = Math.max(BB.x1 - BB.x0, BB.y1 - BB.y0),
		cx = (BB.x0 + BB.x1) / 2,
		cy = (BB.y0 + BB.y1) / 2;
	const b = { x0: cx - side / 2, y0: cy - side / 2, x1: cx + side / 2, y1: cy + side / 2 };
	return svgDoc(vbOf(b, 0), simbol(tema[t]), 'Rosela-SIMRS');
}
export function svgHorizontal(t) {
	const th = tema[t];
	const h = BB.y1 - BB.y0,
		x = BB.x1 + h * 0.2;
	const size = h * 0.44,
		base = 256 + size * 0.36;
	const wm = wordmark(x, base, size, th);
	const b = { x0: BB.x0, y0: BB.y0, x1: wm.box.x1, y1: BB.y1 };
	return svgDoc(vbOf(b, 0), simbol(th) + wm.body, 'Rosela-SIMRS');
}
export function svgTumpuk(t) {
	const th = tema[t];
	const h = BB.y1 - BB.y0;
	const size = h * 0.36,
		base = BB.y1 + h * 0.14 + size * 0.73;
	const a = teks(F.bold, 'Rosela', 0, base, size, -0.015);
	const ax = 256 - (a.box.x0 + a.box.x1) / 2;
	const a2 = teks(F.bold, 'Rosela', ax, base, size, -0.015);
	const s2 = size * 0.42,
		base2 = a2.box.y1 + s2 * 1.15;
	const bb = teks(F.semi, 'SIMRS', 0, base2, s2, 0.12);
	const bx = 256 - (bb.box.x0 + bb.box.x1) / 2;
	const b2 = teks(F.semi, 'SIMRS', bx, base2, s2, 0.12);
	const box = {
		x0: Math.min(BB.x0, a2.box.x0),
		y0: BB.y0,
		x1: Math.max(BB.x1, a2.box.x1),
		y1: b2.box.y1
	};
	return svgDoc(
		vbOf(box, 0),
		simbol(th) + `<path fill="${th.tinta}" d="${a2.d}"/><path fill="${th.aksen}" d="${b2.d}"/>`,
		'Rosela-SIMRS'
	);
}
export function svgTulisan(t) {
	const th = tema[t];
	const wm = wordmark(0, 200, 200, th);
	return svgDoc(vbOf(wm.box, 0), wm.body, 'Rosela-SIMRS');
}
// app icons: tile (rounded, transparent corners) or full-bleed square
export function svgIkon({
	bentuk = 'bulat',
	skala = 0.74,
	ukuran = 'std',
	latar = W.rosela,
	kelopak = W.putih,
	inti = W.merahTua,
	sari = W.sari
} = {}) {
	const geo = GEO[ukuran];
	const b = bbox(geo.petals);
	const side = Math.max(b.x1 - b.x0, b.y1 - b.y0);
	const sc = (512 * skala) / side,
		cx = (b.x0 + b.x1) / 2,
		cy = (b.y0 + b.y1) / 2;
	const tr = `translate(${+(256 - cx * sc).toFixed(2)} ${+(256 - cy * sc).toFixed(2)}) scale(${+sc.toFixed(4)})`;
	const bg = latar
		? bentuk === 'bulat'
			? `<rect width="512" height="512" rx="115" fill="${latar}"/>`
			: `<rect width="512" height="512" fill="${latar}"/>`
		: '';
	return svgDoc(
		'0 0 512 512',
		`${bg}<g transform="${tr}">${simbol({ kelopak, inti, sari, ukuran, mode: inti ? 'warna' : 'mono' })}</g>`,
		'Rosela-SIMRS'
	);
}
export function svgFavicon() {
	const geo = GEO.kecil;
	const b = bbox(geo.petals);
	const side = Math.max(b.x1 - b.x0, b.y1 - b.y0);
	const style = `<style>.p{fill:${W.rosela}}.k{fill:${W.merahTua}}.s{fill:${W.sari}}@media (prefers-color-scheme:dark){.p{fill:${W.roselaMalam}}.k{fill:${W.intiMalam}}}</style>`;
	return svgDoc(
		vbOf(
			{
				x0: (b.x0 + b.x1) / 2 - side / 2,
				y0: (b.y0 + b.y1) / 2 - side / 2,
				x1: (b.x0 + b.x1) / 2 + side / 2,
				y1: (b.y0 + b.y1) / 2 + side / 2
			},
			2
		),
		simbol({ ukuran: 'kecil', kelas: true }),
		'Rosela-SIMRS',
		style
	);
}
function svgLayar(w, h, latar, t, judul) {
	// splash / social image: horizontal lockup centred
	const lk = svgHorizontal(t);
	const vb = lk
		.match(/viewBox="([^"]+)"/)[1]
		.split(' ')
		.map(Number);
	const inner = lk.replace(/^.*?<\/title>/s, '').replace('</svg>\n', '');
	const tw = w * 0.56,
		sc = tw / vb[2],
		th = vb[3] * sc;
	return svgDoc(
		`0 0 ${w} ${h}`,
		`<rect width="${w}" height="${h}" fill="${latar}"/><g transform="translate(${(w - tw) / 2} ${(h - th) / 2}) scale(${sc}) translate(${-vb[0]} ${-vb[1]})">${inner}</g>`,
		judul
	);
}

// raster helpers ----------------------------------------------------------
const png = (svg, w, h) =>
	new Resvg(svg, { fitTo: h ? { mode: 'height', value: h } : { mode: 'width', value: w } })
		.render()
		.asPng();
function icns(entries) {
	// entries: [type, pngBuffer]
	const parts = entries.map(([t, b]) => {
		const hd = Buffer.alloc(8);
		hd.write(t, 0, 'ascii');
		hd.writeUInt32BE(b.length + 8, 4);
		return Buffer.concat([hd, b]);
	});
	const body = Buffer.concat(parts);
	const hd = Buffer.alloc(8);
	hd.write('icns', 0, 'ascii');
	hd.writeUInt32BE(body.length + 8, 4);
	return Buffer.concat([hd, body]);
}
function ico(sizes, svg) {
	// PNG-in-ICO
	const imgs = sizes.map((s) => png(svg, s));
	const n = imgs.length;
	const head = Buffer.alloc(6 + 16 * n);
	head.writeUInt16LE(0, 0);
	head.writeUInt16LE(1, 2);
	head.writeUInt16LE(n, 4);
	let off = 6 + 16 * n;
	imgs.forEach((b, i) => {
		const s = sizes[i];
		const o = 6 + 16 * i;
		head.writeUInt8(s >= 256 ? 0 : s, o);
		head.writeUInt8(s >= 256 ? 0 : s, o + 1);
		head.writeUInt16LE(1, o + 4);
		head.writeUInt16LE(32, o + 6);
		head.writeUInt32LE(b.length, o + 8);
		head.writeUInt32LE(off, o + 12);
		off += b.length;
	});
	return Buffer.concat([head, ...imgs]);
}

// build -------------------------------------------------------------------
if (process.argv[1] === new URL(import.meta.url).pathname) {
	const OUT = process.argv[2];
	if (!OUT) throw new Error('outdir?');
	const put = (rel, data) => {
		const p = path.join(OUT, rel);
		fs.mkdirSync(path.dirname(p), { recursive: true });
		fs.writeFileSync(p, data);
	};
	const T = ['terang', 'gelap', 'hitam', 'putih'];
	const S_ = {};
	for (const t of T) {
		S_[`simbol-${t}`] = svgSimbol(t);
		S_[`logo-horizontal-${t}`] = svgHorizontal(t);
		S_[`logo-tumpuk-${t}`] = svgTumpuk(t);
		S_[`tulisan-${t}`] = svgTulisan(t);
	}
	const ikon = svgIkon(),
		ikonPenuh = svgIkon({ bentuk: 'penuh', skala: 0.7 }),
		ikonKecil = svgIkon({ ukuran: 'kecil', skala: 0.8 });
	const ikonTerang = svgIkon({ latar: W.putih, kelopak: W.rosela, inti: W.merahTua });
	Object.assign(S_, {
		'ikon-aplikasi': ikon,
		'ikon-aplikasi-penuh': ikonPenuh,
		'ikon-aplikasi-kecil': ikonKecil,
		'ikon-aplikasi-terang': ikonTerang
	});
	for (const [n, s] of Object.entries(S_)) put(`svg/rosela-${n}.svg`, s);

	// PNG
	for (const t of T) {
		for (const w of [256, 512, 1024])
			put(`png/simbol/rosela-simbol-${t}-${w}.png`, png(S_[`simbol-${t}`], w));
		for (const w of [600, 1200, 2400])
			put(
				`png/logo-horizontal/rosela-logo-horizontal-${t}-${w}.png`,
				png(S_[`logo-horizontal-${t}`], w)
			);
		for (const w of [512, 1024])
			put(`png/logo-tumpuk/rosela-logo-tumpuk-${t}-${w}.png`, png(S_[`logo-tumpuk-${t}`], w));
	}
	for (const s of [64, 128, 256, 512, 1024])
		put(`png/ikon-aplikasi/rosela-ikon-aplikasi-${s}.png`, png(s <= 64 ? ikonKecil : ikon, s));
	for (const s of [512, 1024])
		put(`png/ikon-aplikasi/rosela-ikon-aplikasi-penuh-${s}.png`, png(ikonPenuh, s));

	// web
	put('web/favicon.svg', svgFavicon());
	put('web/favicon.ico', ico([16, 32, 48], ikonKecil));
	put('web/apple-touch-icon.png', png(ikonPenuh, 180));
	put('web/icon-192.png', png(ikon, 192));
	put('web/icon-512.png', png(ikon, 512));
	put('web/icon-maskable-512.png', png(svgIkon({ bentuk: 'penuh', skala: 0.6 }), 512));
	put(
		'web/og-image-1200x630.png',
		png(svgLayar(1200, 630, W.kertas, 'terang', 'Rosela-SIMRS'), 1200)
	);
	put(
		'kiosk/layar-pembuka-1920x1080.png',
		png(svgLayar(1920, 1080, W.malam, 'gelap', 'Rosela-SIMRS'), 1920)
	);
	put(
		'kiosk/layar-pembuka-1080x1920.png',
		png(svgLayar(1080, 1920, W.malam, 'gelap', 'Rosela-SIMRS'), 1080)
	);

	// Tauri (desktop + kiosk): same file names as src-tauri/icons
	const tauri = {
		'32x32.png': 32,
		'64x64.png': 64,
		'128x128.png': 128,
		'128x128@2x.png': 256,
		'icon.png': 1024,
		'Square30x30Logo.png': 30,
		'Square44x44Logo.png': 44,
		'Square71x71Logo.png': 71,
		'Square89x89Logo.png': 89,
		'Square107x107Logo.png': 107,
		'Square142x142Logo.png': 142,
		'Square150x150Logo.png': 150,
		'Square284x284Logo.png': 284,
		'Square310x310Logo.png': 310,
		'StoreLogo.png': 50
	};
	for (const [n, s] of Object.entries(tauri)) put(`tauri/${n}`, png(s <= 64 ? ikonKecil : ikon, s));
	put('tauri/icon.ico', ico([16, 24, 32, 48, 64, 256], ikonKecil));
	put(
		'tauri/icon.icns',
		icns([
			['ic11', png(ikonKecil, 32)],
			['ic12', png(ikonKecil, 64)],
			['ic07', png(ikon, 128)],
			['ic13', png(ikon, 256)],
			['ic08', png(ikon, 256)],
			['ic14', png(ikon, 512)],
			['ic09', png(ikon, 512)],
			['ic10', png(ikon, 1024)]
		])
	);

	// Expo (apps/mobile/assets)
	put('expo/icon.png', png(ikonPenuh, 1024));
	put(
		'expo/android-icon-background.png',
		png(svgDoc('0 0 512 512', `<rect width="512" height="512" fill="${W.rosela}"/>`, 'bg'), 512)
	);
	put('expo/android-icon-foreground.png', png(svgIkon({ latar: null, skala: 0.56 }), 512));
	put(
		'expo/android-icon-monochrome.png',
		png(svgIkon({ latar: null, skala: 0.56, inti: null }), 512)
	);
	put('expo/splash-icon.png', png(svgIkon({ latar: null, skala: 0.9, kelopak: W.rosela }), 1024));
	put('expo/favicon.png', png(ikonKecil, 48));
	console.log('selesai', OUT);
}
