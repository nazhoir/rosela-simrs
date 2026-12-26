<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The laboratory: today's orders, specimen collection, results with flags
     against the reference, validation and the printed report; and the list
     of tests the laboratory offers. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const can = {
		write: session.can('lab.result.write'),
		validate: session.can('lab.result.validate'),
		tests: session.can('lab.test.manage')
	};
	type Status = Schemas['LabOrderStatus'];
	const filters: [Status | 'all', string][] = [
		['all', 'Semua'],
		['ordered', t('lab.status.ordered')],
		['collected', t('lab.status.collected')],
		['resulted', t('lab.status.resulted')],
		['validated', t('lab.status.validated')]
	];
	let view = $state<'orders' | 'tests'>('orders');
	let filter = $state<Status | 'all'>('all');
	let orders = $state<Schemas['LabOrderEntry'][]>([]);
	let current = $state<Schemas['LabOrder'] | null>(null);
	let values = $state<Record<string, { value: string; abnormal: boolean; note: string }>>({});
	let correctionReason = $state('');
	let conclusion = $state('');
	let cancelReason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'results' | 'test' | null>(null);

	const counts = $derived(
		Object.fromEntries(
			filters.map(([k]) => [
				k,
				k === 'all' ? orders.length : orders.filter((o) => o.status === k).length
			])
		)
	);
	const shown = $derived(
		(filter === 'all' ? orders : orders.filter((o) => o.status === filter)).toSorted((a, b) =>
			a.priority === b.priority ? 0 : a.priority === 'urgent' ? -1 : 1
		)
	);

	async function loadOrders() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/lab/orders', {
			params: { path: { facility_id } }
		});
		if (data) orders = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		loadOrders();
		const timer = setInterval(loadOrders, 30_000);
		return () => clearInterval(timer);
	});

	function take(o: Schemas['LabOrder']) {
		current = o;
		conclusion = o.conclusion ?? '';
		correctionReason = '';
		cancelReason = '';
		values = Object.fromEntries(
			o.items.map((i) => [
				i.id,
				{
					value: i.result?.value_numeric ?? i.result?.value_text ?? '',
					abnormal: i.result?.flag === 'abnormal',
					note: i.result?.note ?? ''
				}
			])
		);
	}

	async function open(id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/lab/orders/{order_id}',
			{
				params: { path: { facility_id, order_id: id } }
			}
		);
		if (data) take(data);
		else failure = errorText(error);
	}

	function openResults() {
		if (!current) return;
		take(current);
		failure = null;
		dialog = 'results';
	}

	async function after(res: { data?: Schemas['LabOrder']; error?: unknown }) {
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			take(res.data);
			await loadOrders();
		} else failure = errorText(res.error);
	}

	async function collect() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/collect', {
				params: { path: { facility_id, order_id: current!.entry.id } }
			})
		);
	}

	async function saveResults(e: SubmitEvent) {
		e.preventDefault();
		const o = current!;
		// Only what changed: every value sent is kept as a new entry.
		const items = o.items
			.filter((i) => {
				const v = values[i.id];
				if (!v || v.value.trim() === '') return false;
				const before = i.result?.value_numeric ?? i.result?.value_text ?? '';
				return (
					!i.result ||
					v.value !== before ||
					v.abnormal !== (i.result.flag === 'abnormal') ||
					v.note !== (i.result.note ?? '')
				);
			})
			.map((i) => ({
				order_item_id: i.id,
				value: values[i.id]!.value,
				abnormal: values[i.id]!.abnormal,
				note: values[i.id]!.note || undefined
			}));
		if (items.length === 0) {
			failure = 'Belum ada hasil yang diisi atau diubah.';
			return;
		}
		busy = true;
		await after(
			await api.PUT('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/results', {
				params: { path: { facility_id, order_id: o.entry.id } },
				body: { items, correction_reason: correctionReason || undefined }
			})
		);
	}

	async function validate() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/validate', {
				params: { path: { facility_id, order_id: current!.entry.id } },
				body: { conclusion: conclusion || undefined }
			})
		);
	}

	async function cancel() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/cancel', {
				params: { path: { facility_id, order_id: current!.entry.id } },
				body: { reason: cancelReason }
			})
		);
	}

	function flagTone(flag: string): 'neutral' | 'danger' | 'primary' {
		if (flag.startsWith('critical')) return 'danger';
		return flag === 'normal' ? 'neutral' : 'primary';
	}

	// ----- the test list ----------------------------------------------------------
	let tests = $state<Schemas['LabTest'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	const emptyTest = {
		code: '',
		name: '',
		section: '',
		specimen: 'whole_blood' as Schemas['Specimen'],
		value_type: 'numeric' as Schemas['ValueType'],
		unit: '',
		reference_low: '',
		reference_high: '',
		reference_text: '',
		critical_low: '',
		critical_high: '',
		loinc_code: '',
		tariff_id: '',
		position: 0
	};
	let test = $state({ ...emptyTest });
	let testEdit = $state<string | null>(null);
	async function loadTests() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/lab/tests', {
			params: { path: { facility_id }, query: { all: true } }
		});
		tests = data?.items ?? [];
	}
	const specimens: Schemas['Specimen'][] = [
		'whole_blood',
		'serum',
		'plasma',
		'urine',
		'stool',
		'sputum',
		'swab',
		'csf',
		'other'
	];
	$effect(() => {
		if (view !== 'tests') return;
		void loadTests();
		api
			.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } })
			.then(({ data }) => (tariffs = data?.items ?? []));
	});
	function addTest() {
		failure = null;
		testEdit = null;
		test = { ...emptyTest };
		dialog = 'test';
	}
	async function saveTest(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const blank = (v: string) => (v.trim() === '' ? undefined : v.trim());
		const current = tests.find((x) => x.id === testEdit);
		const body = {
			...test,
			unit: blank(test.unit),
			reference_low: blank(test.reference_low),
			reference_high: blank(test.reference_high),
			reference_text: blank(test.reference_text),
			critical_low: blank(test.critical_low),
			critical_high: blank(test.critical_high),
			loinc_code: blank(test.loinc_code),
			tariff_id: blank(test.tariff_id),
			position: Number(test.position) || 0,
			is_active: current?.is_active ?? true
		};
		const { error } = testEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/lab/tests/{test_id}', {
					params: { path: { facility_id, test_id: testEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/lab/tests', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			await loadTests();
		}
	}
	function editTest(x: Schemas['LabTest']) {
		failure = null;
		dialog = 'test';
		testEdit = x.id;
		test = {
			code: x.code,
			name: x.name,
			section: x.section,
			specimen: x.specimen,
			value_type: x.value_type,
			unit: x.unit ?? '',
			reference_low: x.reference_low ?? '',
			reference_high: x.reference_high ?? '',
			reference_text: x.reference_text ?? '',
			critical_low: x.critical_low ?? '',
			critical_high: x.critical_high ?? '',
			loinc_code: x.loinc_code ?? '',
			tariff_id: x.tariff_id ?? '',
			position: x.position
		};
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.laboratory')}</h1>
		<p class="text-sm text-muted-foreground">
			Permintaan dari poli hari ini. Cito tampil paling atas.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		<Button
			size="sm"
			variant={view === 'orders' ? 'default' : 'outline'}
			onclick={() => (view = 'orders')}
		>
			Permintaan
		</Button>
		{#if can.tests}
			<Button
				size="sm"
				variant={view === 'tests' ? 'default' : 'outline'}
				onclick={() => (view = 'tests')}
			>
				Daftar pemeriksaan
			</Button>
		{/if}
	</div>
</div>

<FormError message={dialog ? null : failure} />

{#if view === 'orders'}
	<div class="flex flex-wrap gap-1.5 print:hidden" role="group" aria-label="Saring status">
		{#each filters as [key, label] (key)}
			<Button
				size="sm"
				variant={filter === key ? 'default' : 'outline'}
				onclick={() => (filter = key)}
			>
				{label} <span class="tabular-nums opacity-70">{counts[key]}</span>
			</Button>
		{/each}
	</div>
	<div class="flex flex-wrap items-start gap-4">
		<Card class="min-w-72 flex-[1_1_320px] print:hidden">
			<ul class="grid gap-1">
				{#each shown as o (o.id)}
					<li>
						<button
							class="grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current
								?.entry.id === o.id
								? 'bg-secondary'
								: ''}"
							onclick={() => open(o.id)}
						>
							<span class="flex items-center justify-between gap-2">
								<span class="font-semibold">{o.patient_name}</span>
								{#if o.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
							</span>
							<span class="text-xs text-muted-foreground">
								{o.number} · {o.unit_name} · {formatTime(o.ordered_at)} · {o.item_count} pemeriksaan
							</span>
							<span class="text-xs">{t(`lab.status.${o.status}`)}</span>
						</button>
					</li>
				{:else}
					<li class="px-3 py-6 text-center text-sm text-muted-foreground">Belum ada permintaan.</li>
				{/each}
			</ul>
		</Card>

		<section class="grid min-w-0 flex-[3_1_520px] gap-4">
			{#if current}
				<Card>
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<p class="text-lg font-bold">{current.entry.patient_name}</p>
							<p class="text-sm text-muted-foreground">
								No. RM {current.entry.mrn} · {sexShort(current.entry.sex)} · {current.entry
									.age_years} tahun · {current.entry.unit_name}
							</p>
							<p class="text-sm text-muted-foreground">
								{current.entry.number} · diminta {current.entry.ordered_by_name}, {formatDateTime(
									current.entry.ordered_at
								)}
							</p>
							{#if current.clinical_note}<p class="mt-1 text-sm">
									Klinis: {current.clinical_note}
								</p>{/if}
						</div>
						<span class="flex gap-1">
							{#if current.entry.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
							<Badge tone={current.entry.status === 'validated' ? 'success' : 'neutral'}>
								{t(`lab.status.${current.entry.status}`)}
							</Badge>
						</span>
					</div>
					{#if current.has_critical}
						<p
							class="mt-3 rounded-md bg-destructive/10 px-3 py-2 text-sm font-semibold text-destructive"
						>
							Ada nilai kritis. Hubungi dokter pengirim dan catat pelaporannya.
						</p>
					{/if}
				</Card>

				{#if current.entry.status === 'ordered' && can.write}
					<Card title="Pengambilan sampel" class="print:hidden">
						<p class="mb-3 text-sm text-muted-foreground">
							Sampel: {[...new Set(current.items.map((i) => t(`lab.specimen.${i.specimen}`)))].join(
								', '
							)}. Beri label nomor {current.entry.number} pada wadah.
						</p>
						<Button loading={busy} onclick={collect}>Sampel sudah diambil</Button>
					</Card>
				{/if}

				<Card title="Hasil pemeriksaan">
					<div class="overflow-x-auto">
						<table class="w-full text-left text-sm">
							<thead class="border-b text-muted-foreground">
								<tr>
									<th class="px-2 py-2 font-medium">Pemeriksaan</th>
									<th class="px-2 py-2 font-medium">Hasil</th>
									<th class="px-2 py-2 font-medium">Satuan</th>
									<th class="px-2 py-2 font-medium">Nilai rujukan</th>
								</tr>
							</thead>
							<tbody class="divide-y">
								{#each current.items as i (i.id)}
									<tr class="align-top">
										<td class="px-2 py-2">
											<span class="font-medium">{i.test_name}</span>
											<span class="block text-xs text-muted-foreground">{i.section}</span>
										</td>
										<td class="grid gap-1 px-2 py-2">
											{#if i.result}
												<span>
													<Badge tone={flagTone(i.result.flag)}>
														{i.result.value_numeric ?? i.result.value_text}
														{i.result.flag === 'normal' ? '' : t(`lab.flag.${i.result.flag}`)}
													</Badge>
												</span>
												{#if i.result.note}
													<span class="text-xs">{i.result.note}</span>
												{/if}
												{#if i.result.correction_reason}
													<span class="text-xs text-muted-foreground">
														Dikoreksi: {i.result.correction_reason}
													</span>
												{/if}
												{#each i.replaced as r (r.entered_at)}
													<span class="text-xs text-muted-foreground line-through">
														{r.value_numeric ?? r.value_text}
													</span>
												{/each}
											{/if}
										</td>
										<td class="px-2 py-2">{i.unit ?? ''}</td>
										<td class="px-2 py-2 text-muted-foreground">{i.reference ?? '-'}</td>
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					{#if can.write && ['collected', 'resulted', 'validated'].includes(current.entry.status)}
						<Button class="mt-3 print:hidden" onclick={openResults}>
							{current.entry.status === 'validated'
								? 'Koreksi hasil'
								: current.entry.status === 'resulted'
									? 'Ubah hasil'
									: 'Isi hasil'}
						</Button>
					{/if}
					{#if current.conclusion}<p class="mt-3 text-sm">Kesimpulan: {current.conclusion}</p>{/if}
					{#if current.validated_at}
						<p class="mt-2 text-sm text-muted-foreground">
							Divalidasi {current.validated_by_name}, {formatDateTime(current.validated_at)}
						</p>
					{/if}
				</Card>

				{#if current.entry.status === 'resulted' && can.validate}
					<Card title="Validasi" class="print:hidden">
						<div class="grid gap-3">
							<Textarea
								bind:value={conclusion}
								rows={2}
								placeholder="Kesimpulan atau saran (opsional)"
							/>
							<div><Button loading={busy} onclick={validate}>Validasi dan rilis hasil</Button></div>
						</div>
					</Card>
				{/if}

				<div class="flex flex-wrap items-end gap-3 print:hidden">
					{#if current.entry.status === 'validated'}
						<Button variant="outline" onclick={() => window.print()}>Cetak hasil</Button>
					{/if}
					{#if !['validated', 'cancelled'].includes(current.entry.status) && can.write}
						<Field label="Alasan batal" id="cancel-reason">
							<Input id="cancel-reason" bind:value={cancelReason} />
						</Field>
						<Button variant="ghost" disabled={!cancelReason.trim()} onclick={cancel}>
							Batalkan permintaan
						</Button>
					{/if}
				</div>
			{:else}
				<p class="rounded-xl border bg-card p-6 text-muted-foreground">
					Pilih permintaan di daftar untuk mengambil sampel, mengisi hasil atau memvalidasi.
				</p>
			{/if}
		</section>
	</div>
{:else}
	<div><Button onclick={addTest}>Tambah pemeriksaan</Button></div>
	<Card>
		<DataTable
			columns={['Kode', 'Pemeriksaan', 'Kelompok', 'Sampel', 'Rujukan', 'Status', '']}
			rows={tests}
		>
			{#snippet row(x)}
				<td class="px-3 py-2 font-mono text-xs">{x.code}</td>
				<td class="px-3 py-2">{x.name}{x.unit ? ` (${x.unit})` : ''}</td>
				<td class="px-3 py-2">{x.section}</td>
				<td class="px-3 py-2">{t(`lab.specimen.${x.specimen}`)}</td>
				<td class="px-3 py-2 text-muted-foreground">
					{x.reference_low ?? ''}{x.reference_low || x.reference_high
						? ' - '
						: ''}{x.reference_high ?? ''}
					{x.reference_text ?? ''}
				</td>
				<td class="px-3 py-2">
					<Badge tone={x.is_active ? 'success' : 'neutral'}>
						{x.is_active ? 'Aktif' : 'Nonaktif'}
					</Badge>
				</td>
				<td class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => editTest(x)}>Ubah</Button>
				</td>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Dialog
	open={dialog === 'results' && !!current}
	title="Hasil pemeriksaan"
	description={current ? `${current.entry.patient_name} · ${current.entry.number}` : undefined}
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	{#if current}
		<form class="grid gap-4" onsubmit={saveResults} novalidate>
			<ul class="grid gap-3">
				{#each current.items as i (i.id)}
					{#if values[i.id]}
						<li
							class="grid gap-3 rounded-lg border p-3 sm:grid-cols-[1fr_12rem_1fr] sm:items-start"
						>
							<div class="text-sm">
								<p class="font-medium">{i.test_name}</p>
								<p class="text-xs text-muted-foreground">
									{i.section}{i.reference ? ` · rujukan ${i.reference}` : ''}
								</p>
							</div>
							<div class="grid gap-1.5">
								<div class="flex items-center gap-2">
									<Input
										bind:value={values[i.id]!.value}
										inputmode={i.value_type === 'numeric' ? 'decimal' : 'text'}
										aria-label="Hasil {i.test_name}"
									/>
									{#if i.unit}<span class="text-sm text-muted-foreground">{i.unit}</span>{/if}
								</div>
								{#if i.value_type === 'text'}
									<label class="flex items-center gap-1.5 text-xs">
										<input type="checkbox" bind:checked={values[i.id]!.abnormal} /> Di luar rujukan
									</label>
								{/if}
							</div>
							<Input
								bind:value={values[i.id]!.note}
								placeholder="Catatan (opsional)"
								aria-label="Catatan {i.test_name}"
							/>
						</li>
					{/if}
				{/each}
			</ul>
			{#if current.entry.status === 'validated'}
				<Field label="Alasan koreksi" id="correction">
					<Input
						id="correction"
						bind:value={correctionReason}
						placeholder="Wajib untuk hasil yang sudah dirilis"
					/>
				</Field>
			{/if}
			<FormActions label="Simpan hasil" loading={busy} oncancel={() => (dialog = null)} />
		</form>
	{/if}
</Dialog>

<Dialog
	open={dialog === 'test'}
	title={testEdit ? 'Ubah pemeriksaan' : 'Tambah pemeriksaan'}
	description="Nilai rujukan dan batas kritis dipakai untuk menandai hasil. Kode LOINC dipakai saat mengirim ke SATUSEHAT."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveTest} novalidate>
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			<Field label="Kode" id="t-code">
				<Input id="t-code" bind:value={test.code} disabled={!!testEdit} />
			</Field>
			<Field label="Nama" id="t-name"><Input id="t-name" bind:value={test.name} /></Field>
			<Field label="Kelompok" id="t-section">
				<Input id="t-section" bind:value={test.section} placeholder="Hematologi" />
			</Field>
			<Field label="Sampel" id="t-specimen">
				<Select id="t-specimen" bind:value={test.specimen}>
					{#each specimens as s (s)}<option value={s}>{t(`lab.specimen.${s}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Jenis hasil" id="t-type">
				<Select id="t-type" bind:value={test.value_type}>
					<option value="numeric">Angka</option>
					<option value="text">Teks</option>
				</Select>
			</Field>
			<Field label="Satuan" id="t-unit">
				<Input id="t-unit" bind:value={test.unit} placeholder="g/dL" />
			</Field>
			{#if test.value_type === 'numeric'}
				<Field label="Rujukan bawah" id="t-low">
					<Input id="t-low" bind:value={test.reference_low} inputmode="decimal" />
				</Field>
				<Field label="Rujukan atas" id="t-high">
					<Input id="t-high" bind:value={test.reference_high} inputmode="decimal" />
				</Field>
				<Field label="Kritis bawah" id="t-clow">
					<Input id="t-clow" bind:value={test.critical_low} inputmode="decimal" />
				</Field>
				<Field label="Kritis atas" id="t-chigh">
					<Input id="t-chigh" bind:value={test.critical_high} inputmode="decimal" />
				</Field>
			{/if}
			<Field label="Rujukan teks" id="t-text">
				<Input id="t-text" bind:value={test.reference_text} placeholder="Negatif" />
			</Field>
			<Field label="Kode LOINC" id="t-loinc">
				<Input id="t-loinc" bind:value={test.loinc_code} />
			</Field>
			<Field label="Tarif" id="t-tariff">
				<Select id="t-tariff" bind:value={test.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}<option value={x.id}>
							{x.name}
						</option>{/each}
				</Select>
			</Field>
		</div>
		<FormActions
			label={testEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
