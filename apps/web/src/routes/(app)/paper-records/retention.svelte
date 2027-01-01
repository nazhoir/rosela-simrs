<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- How long folders are kept, which are due, and the minutes of destruction. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import {
		Alert,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { given, toggle } from '#lib/forms.js';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	const manages = session.can('filing.retention.manage');
	const groups = [
		['to_inactive', 'Jadi inaktif'],
		['to_destroy', 'Boleh dimusnahkan'],
		['held', 'Ditahan'],
		['destroyed', 'Sudah dimusnahkan']
	] as const;
	let group = $state<(typeof groups)[number][0]>('to_inactive');
	let rule = $state<Schemas['RetentionSetting'] | null>(null);
	let rows = $state<Schemas['RecordFolder'][]>([]);
	let minutes = $state<Schemas['FolderDisposal'][]>([]);
	let picked = $state<string[]>([]);
	let dialog = $state<'rule' | 'retire' | 'destroy' | 'register' | null>(null);
	let years = $state({ active_years: 5, keep_years: 25 });
	let place = $state('');
	let until = $state(today());
	let form = $state({ number: '', destroyed_on: today(), method: '', team: '', kept: '' });
	let done = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load(which: typeof group) {
		picked = [];
		const [a, b, c] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/paper-records/folders', {
				params: { ...params, query: { group: which } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/paper-records/retention', { params }),
			api.GET('/api/v1/facilities/{facility_id}/paper-records/disposals', { params })
		]);
		rows = a.data?.items ?? [];
		rule = b.data ?? null;
		minutes = c.data?.items ?? [];
		failure = a.data ? null : errorText(a.error);
	}
	$effect(() => {
		void load(group);
	});

	function show(which: NonNullable<typeof dialog>) {
		failure = null;
		done = null;
		if (rule) years = { ...rule };
		dialog = which;
	}

	async function finish(error: unknown, text: string) {
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		dialog = null;
		await load(group);
		done = text;
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const patient_ids = picked;
		if (dialog === 'rule') {
			const { error } = await api.PUT(
				'/api/v1/facilities/{facility_id}/paper-records/retention',
				{
					params,
					body: {
						active_years: Number(years.active_years),
						keep_years: Number(years.keep_years)
					}
				}
			);
			await finish(error, 'Masa simpan disimpan.');
		} else if (dialog === 'retire') {
			const { data, error } = await api.POST(
				'/api/v1/facilities/{facility_id}/paper-records/folders/retire',
				{ params, body: { patient_ids, place: given(place) } }
			);
			await finish(error, `${data?.folders} berkas kini inaktif.`);
		} else if (dialog === 'register') {
			const { data, error } = await api.POST(
				'/api/v1/facilities/{facility_id}/paper-records/folders/register',
				{ params, body: { until } }
			);
			await finish(error, `${data?.folders} berkas didaftarkan.`);
		} else {
			const { data, error } = await api.POST(
				'/api/v1/facilities/{facility_id}/paper-records/disposals',
				{ params, body: { ...form, kept: given(form.kept), patient_ids } }
			);
			await finish(error, `Pemusnahan ${data?.folders} berkas dicatat.`);
		}
	}

	async function saveList(d: Schemas['FolderDisposal']) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/paper-records/disposals/{disposal_id}/folders',
			{ params: { path: { facility_id, disposal_id: d.id } } }
		);
		failure = data ? null : errorText(error);
		if (!data) return;
		const body = data.items.map((f) => [f.mrn, f.full_name, f.last_visit, f.place ?? '']);
		const head = ['No. RM', 'Pasien', 'Kunjungan terakhir', 'Rak'];
		downloadCsv(`pemusnahan-${d.destroyed_on}.csv`, toCsv([head, ...body]));
	}

	const titles = {
		rule: 'Ubah masa simpan',
		retire: 'Jadikan inaktif',
		register: 'Daftarkan berkas lama',
		destroy: 'Catat pemusnahan'
	};
	const picks = $derived(manages && (group === 'to_inactive' || group === 'to_destroy'));
</script>

{#if !dialog}<FormError message={failure} />{/if}
{#if done}<Alert tone="success">{done}</Alert>{/if}
<Card title="Masa simpan">
	{#if rule}
		<p class="text-sm">
			Berkas jadi inaktif setelah <strong>{rule.active_years} tahun</strong> tanpa kunjungan, dan
			boleh dimusnahkan setelah <strong>{rule.keep_years} tahun</strong>.
		</p>
		{#if rule.keep_years < 25}
			<p class="mt-1 text-sm text-destructive">
				Di bawah 25 tahun. Pastikan kebijakan fasilitas dan aturan yang berlaku membolehkannya.
			</p>
		{/if}
	{/if}
	<p class="mt-1 text-sm text-muted-foreground">
		Permenkes 24 Tahun 2022 pasal 39 mewajibkan data rekam medis elektronik disimpan paling singkat 25
		tahun sejak kunjungan terakhir. Aturan itu tidak menyebut berkas kertas, jadi angkanya diatur di
		sini.
	</p>
	{#if manages}
		<div class="mt-3 flex flex-wrap gap-2">
			<Button size="sm" variant="outline" onclick={() => show('rule')}>Ubah masa simpan</Button>
			<Button size="sm" variant="outline" onclick={() => show('register')}>
				Daftarkan berkas lama
			</Button>
		</div>
	{/if}
</Card>
<Card title="Berkas menurut masa simpan">
	<div class="mb-3 flex flex-wrap items-center justify-between gap-3">
		<ViewSwitch views={groups} bind:value={group} label="Kelompok" />
		{#if picks}
			<Button
				size="sm"
				disabled={!picked.length}
				onclick={() => show(group === 'to_inactive' ? 'retire' : 'destroy')}
			>
				{group === 'to_inactive' ? 'Jadikan inaktif' : 'Catat pemusnahan'} ({picked.length})
			</Button>
		{/if}
	</div>
	{#if picks && rows.length}
		<label class="mb-2 flex items-center gap-2 text-sm">
			<Checkbox
				checked={picked.length === rows.length}
				onCheckedChange={(on) => (picked = on ? rows.map((r) => r.patient_id) : [])}
			/>
			Pilih semua {rows.length} berkas{rows.length === 500 ? ' pertama' : ''}
		</label>
	{/if}
	<DataTable
		columns={['Pasien', 'Kunjungan terakhir', 'Rak', 'Hasil pindai', 'Keterangan']}
		{rows}
		empty="Tidak ada berkas di kelompok ini."
	>
		{#snippet row(f)}
			<Table.Cell class="px-3 py-2">
				<div class="flex items-center gap-2">
					{#if picks}
						<Checkbox
							aria-label={`Pilih ${f.full_name}`}
							checked={picked.includes(f.patient_id)}
							onCheckedChange={(on) => (picked = toggle(picked, f.patient_id, !!on))}
						/>
					{/if}
					<div>
						<p class="font-medium">{f.full_name}</p>
						<p class="text-xs text-muted-foreground">{f.mrn}</p>
					</div>
				</div>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(f.last_visit)}</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">{f.place ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{f.scans ? `${f.scans} dokumen` : 'Belum ada'}</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{#if f.hold_reason}
					Ditahan: {f.hold_reason}
				{:else if f.borrower}
					Dipinjam {f.borrower}
				{:else if f.away_to}
					Di {f.away_to}
				{:else}
					-
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
<Card title="Berita acara pemusnahan">
	<DataTable
		columns={['Nomor', 'Tanggal', 'Berkas', 'Cara', 'Tim', '']}
		rows={minutes}
		empty="Belum ada pemusnahan yang dicatat."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2 font-medium">{d.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(d.destroyed_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{d.folders}</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{d.method}
				{#if d.kept}<p class="text-xs text-muted-foreground">Disimpan: {d.kept}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-pre-line">{d.team}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" onclick={() => saveList(d)}>Unduh daftar</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if dialog}
	<Dialog open title={titles[dialog]} error={failure} onclose={() => (dialog = null)}>
		<form class="grid gap-4" onsubmit={submit}>
			{#if dialog === 'rule'}
				<Field label="Inaktif setelah (tahun)" id="active_years">
					<Input
						id="active_years"
						type="number"
						min={1}
						max={100}
						required
						bind:value={years.active_years}
					/>
				</Field>
				<Field label="Boleh dimusnahkan setelah (tahun)" id="keep_years">
					<Input
						id="keep_years"
						type="number"
						min={1}
						max={100}
						required
						bind:value={years.keep_years}
					/>
				</Field>
			{:else if dialog === 'retire'}
				<p class="text-sm">{picked.length} berkas dikeluarkan dari rak aktif.</p>
				<Field label="Pindah ke (opsional)" id="place" hint="Kosongkan bila raknya tetap.">
					<Input id="place" maxlength={200} bind:value={place} />
				</Field>
			{:else if dialog === 'register'}
				<p class="text-sm">
					Semua pasien yang terdaftar sampai tanggal ini dan belum punya berkas dicatat punya map
					kertas. Pakai sekali saat mulai memakai halaman ini.
				</p>
				<Field label="Pasien terdaftar sampai" id="until">
					<Input id="until" type="date" required max={today()} bind:value={until} />
				</Field>
			{:else}
				<p class="text-sm">
					{picked.length} berkas kertas dicatat sudah dimusnahkan. Catatan ini tidak bisa diurungkan.
					Rekam medis elektronik pasien tetap ada.
				</p>
				<Field label="Nomor berita acara" id="number">
					<Input id="number" required maxlength={80} bind:value={form.number} />
				</Field>
				<Field label="Tanggal pemusnahan" id="destroyed_on">
					<Input
						id="destroyed_on"
						type="date"
						required
						max={today()}
						bind:value={form.destroyed_on}
					/>
				</Field>
				<Field label="Cara pemusnahan" id="method">
					<Input id="method" required maxlength={200} bind:value={form.method} />
				</Field>
				<Field label="Tim dan saksi" id="team">
					<Textarea id="team" required rows={3} maxlength={1000} bind:value={form.team} />
				</Field>
				<Field
					label="Lembar yang tetap disimpan (opsional)"
					id="kept"
					hint="Misalnya ringkasan pulang dan persetujuan tindakan."
				>
					<Textarea id="kept" rows={2} maxlength={1000} bind:value={form.kept} />
				</Field>
			{/if}
			<FormActions label="Simpan" loading={busy} oncancel={() => (dialog = null)} />
		</form>
	</Dialog>
{/if}
