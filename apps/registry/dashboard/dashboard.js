// SPDX-License-Identifier: AGPL-3.0-or-later
// Draws the registry summary (/v1/summary) as numbers and bars.
const kinds = {
	clinic: 'Klinik',
	hospital_a: 'RS kelas A',
	hospital_b: 'RS kelas B',
	hospital_c: 'RS kelas C',
	hospital_d: 'RS kelas D',
	other: 'Lainnya'
};
const label = (k) => (k === 'other' ? 'Lainnya' : k === 'unknown' ? 'Tidak diisi' : k);

function el(tag, cls, text) {
	const e = document.createElement(tag);
	if (cls) e.className = cls;
	if (text !== undefined) e.textContent = text;
	return e;
}

function bars(id, groups, name = label) {
	const box = document.getElementById(id);
	box.replaceChildren();
	if (!groups.length) {
		box.append(el('p', 'muted', 'Belum cukup data.'));
		return;
	}
	const max = Math.max(...groups.map((g) => g.count));
	for (const g of groups) {
		const row = el('div', 'bar');
		row.append(el('span', 'key', name(g.key)));
		const track = el('span', 'track');
		const fill = el('span', 'fill');
		fill.style.width = `${Math.max(4, (g.count / max) * 100)}%`;
		track.append(fill);
		row.append(track, el('span', 'count', String(g.count)));
		box.append(row);
	}
}

async function load() {
	const numbers = document.getElementById('numbers');
	try {
		const res = await fetch('/v1/summary');
		if (!res.ok) throw new Error(String(res.status));
		const s = await res.json();
		numbers.replaceChildren(
			...[
				['Instalasi aktif 30 hari', s.installations_active],
				['Instalasi tercatat', s.installations],
				['Fasilitas terdaftar', s.facilities],
				['Fasilitas mengirim statistik', s.reporting_facilities]
			].map(([t, n]) => {
				const c = el('div', 'number');
				c.append(el('strong', '', String(n)), el('span', '', t));
				return c;
			})
		);
		bars('versions', s.versions);
		bars('kinds', s.facility_kinds, (k) => kinds[k] ?? label(k));
		bars('provinces', s.provinces);
		bars('modules', s.modules);
		bars('visits', s.monthly_visits);
		document.getElementById('month').textContent = s.stats_month
			? `Statistik bulan ${s.stats_month}.`
			: 'Belum ada statistik bulanan.';
	} catch {
		numbers.replaceChildren(el('p', 'muted', 'Ringkasan belum bisa dimuat.'));
	}
}

load();
