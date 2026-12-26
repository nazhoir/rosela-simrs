<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Radiology: today's orders by modality (the worklist the modalities take
     by accession number), performing, the radiologist's report and
     addenda, the printed report; the examination list and the PACS viewer
     link. -->
<script lang="ts">
	function openViewer(link: string | null | undefined) {
		if (link) window.open(link, '_blank', 'noopener,noreferrer');
	}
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
	import { formatDate, formatTime, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const can = {
		perform: session.can('radiology.exam.perform'),
		report: session.can('radiology.report.write'),
		manage: session.can('radiology.exam.manage')
	};
	const modalities: Schemas['Modality'][] = ['CR', 'DX', 'CT', 'MR', 'US', 'MG', 'FL', 'OT'];
	type Status = Schemas['RadiologyStatus'];
	const filters: [Status | 'all', string][] = [
		['all', 'Semua'],
		['ordered', t('radiology.status.ordered')],
		['performed', t('radiology.status.performed')],
		['reported', t('radiology.status.reported')]
	];
	let view = $state<'orders' | 'exams'>('orders');
	let filter = $state<Status | 'all'>('all');
	let modality = $state<Schemas['Modality'] | ''>('');
	let orders = $state<Schemas['RadiologyOrder'][]>([]);
	let current = $state<Schemas['RadiologyOrder'] | null>(null);
	let perform = $state({ study_instance_uid: '', note: '' });
	let report = $state({ findings: '', impression: '', addendum_reason: '' });
	let cancelReason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'perform' | 'report' | 'exam' | null>(null);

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
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/radiology/orders', {
			params: { path: { facility_id }, query: { modality: modality || undefined } }
		});
		if (data) orders = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void modality;
		loadOrders();
		const timer = setInterval(loadOrders, 30_000);
		return () => clearInterval(timer);
	});

	function take(o: Schemas['RadiologyOrder']) {
		current = o;
		perform = { study_instance_uid: o.study_instance_uid ?? '', note: '' };
		report = {
			findings: o.report?.findings ?? '',
			impression: o.report?.impression ?? '',
			addendum_reason: ''
		};
		cancelReason = '';
	}

	function openDialog(which: 'perform' | 'report') {
		if (current) take(current);
		failure = null;
		dialog = which;
	}

	async function after(res: { data?: Schemas['RadiologyOrder']; error?: unknown }) {
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			take(res.data);
			await loadOrders();
		} else failure = errorText(res.error);
	}

	async function open(id: string) {
		const res = await api.GET('/api/v1/facilities/{facility_id}/radiology/orders/{order_id}', {
			params: { path: { facility_id, order_id: id } }
		});
		if (res.data) take(res.data);
		else failure = errorText(res.error);
	}

	async function savePerform(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/perform', {
				params: { path: { facility_id, order_id: current!.id } },
				body: {
					study_instance_uid: perform.study_instance_uid || undefined,
					note: perform.note || undefined
				}
			})
		);
	}

	async function saveReport(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/report', {
				params: { path: { facility_id, order_id: current!.id } },
				body: {
					findings: report.findings,
					impression: report.impression,
					addendum_reason: report.addendum_reason || undefined
				}
			})
		);
	}

	async function cancel() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/cancel', {
				params: { path: { facility_id, order_id: current!.id } },
				body: { reason: cancelReason }
			})
		);
	}

	// ----- examinations and the PACS viewer -----------------------------------------
	let exams = $state<Schemas['RadiologyExam'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let viewerUrl = $state('');
	const emptyExam = {
		code: '',
		name: '',
		modality: 'DX' as Schemas['Modality'],
		body_part: '',
		loinc_code: '',
		tariff_id: ''
	};
	let exam = $state({ ...emptyExam });
	let examEdit = $state<string | null>(null);
	async function loadExams() {
		const [e, tf, s] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/radiology/exams', {
				params: { path: { facility_id }, query: { all: true } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/radiology/settings', {
				params: { path: { facility_id } }
			})
		]);
		exams = e.data?.items ?? [];
		tariffs = tf.data?.items ?? [];
		viewerUrl = s.data?.viewer_url ?? '';
	}
	$effect(() => {
		if (view === 'exams') loadExams();
	});
	function startExam(x?: Schemas['RadiologyExam']) {
		failure = null;
		examEdit = x?.id ?? null;
		exam = x
			? {
					code: x.code,
					name: x.name,
					modality: x.modality,
					body_part: x.body_part ?? '',
					loinc_code: x.loinc_code ?? '',
					tariff_id: x.tariff_id ?? ''
				}
			: { ...emptyExam };
		dialog = 'exam';
	}
	async function saveExam(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const blank = (v: string) => (v.trim() === '' ? undefined : v.trim());
		const existing = exams.find((x) => x.id === examEdit);
		const body = {
			...exam,
			body_part: blank(exam.body_part),
			loinc_code: blank(exam.loinc_code),
			tariff_id: blank(exam.tariff_id),
			is_active: existing?.is_active ?? true
		};
		const { error } = examEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/radiology/exams/{exam_id}', {
					params: { path: { facility_id, exam_id: examEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/radiology/exams', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			await loadExams();
		}
	}
	async function saveViewer(e: SubmitEvent) {
		e.preventDefault();
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/radiology/settings', {
			params: { path: { facility_id } },
			body: { viewer_url: viewerUrl.trim() || null }
		});
		failure = error ? errorText(error) : null;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.radiology')}</h1>
		<p class="text-sm text-muted-foreground">
			Nomor permintaan dipakai sebagai accession number di modalitas dan PACS.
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
		{#if can.manage}
			<Button
				size="sm"
				variant={view === 'exams' ? 'default' : 'outline'}
				onclick={() => (view = 'exams')}
			>
				Pemeriksaan dan PACS
			</Button>
		{/if}
	</div>
</div>

<FormError message={dialog ? null : failure} />

{#if view === 'orders'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Saring status">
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
		<Field label="Modalitas" id="modality">
			<Select id="modality" bind:value={modality}>
				<option value="">Semua</option>
				{#each modalities as m (m)}<option value={m}>{t(`modality.${m}`)}</option>{/each}
			</Select>
		</Field>
	</div>
	<div class="flex flex-wrap items-start gap-4">
		<Card class="min-w-72 flex-[1_1_320px] print:hidden">
			<ul class="grid gap-1">
				{#each shown as o (o.id)}
					<li>
						<button
							class="grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current?.id ===
							o.id
								? 'bg-secondary'
								: ''}"
							onclick={() => open(o.id)}
						>
							<span class="flex items-center justify-between gap-2">
								<span class="font-semibold">{o.patient_name}</span>
								{#if o.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
							</span>
							<span class="text-xs text-muted-foreground">
								{o.exam_name} · {o.modality} · {formatTime(o.ordered_at)}
							</span>
							<span class="text-xs">{t(`radiology.status.${o.status}`)}</span>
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
							<p class="text-lg font-bold">{current.patient_name}</p>
							<p class="text-sm text-muted-foreground">
								No. RM {current.mrn} · {sexShort(current.sex)} · {formatDate(current.birth_date)}
								({current.age_years} tahun) · {current.unit_name}
							</p>
							<p class="mt-1 text-sm">
								<strong>{current.exam_name}</strong>
								{current.body_part ? `· ${current.body_part}` : ''} · {t(
									`modality.${current.modality}`
								)}
							</p>
							<p class="font-mono text-xs text-muted-foreground">Accession {current.number}</p>
							<p class="text-sm text-muted-foreground">
								Diminta {current.ordered_by_name}, {formatDateTime(current.ordered_at)}
							</p>
							{#if current.clinical_note}<p class="mt-1 text-sm">
									Klinis: {current.clinical_note}
								</p>{/if}
						</div>
						<span class="flex gap-1">
							{#if current.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
							<Badge tone={current.status === 'reported' ? 'success' : 'neutral'}>
								{t(`radiology.status.${current.status}`)}
							</Badge>
						</span>
					</div>
					{#if current.viewer_link}
						<button
							type="button"
							class="mt-3 inline-block text-sm font-semibold text-primary underline print:hidden"
							onclick={() => openViewer(current?.viewer_link)}
						>
							Buka gambar di PACS
						</button>
					{/if}
					{#if current.performed_at}
						<p class="mt-2 text-sm text-muted-foreground">
							Dikerjakan {current.performed_by_name}, {formatDateTime(current.performed_at)}
							{current.performed_note ? `· ${current.performed_note}` : ''}
						</p>
					{/if}
				</Card>

				{#if current.status === 'ordered' && can.perform}
					<Card title="Pemeriksaan dikerjakan" class="print:hidden">
						<Button onclick={() => openDialog('perform')}>Tandai sudah dikerjakan</Button>
					</Card>
				{/if}

				{#if current.report}
					<Card title="Ekspertise">
						<p class="text-sm whitespace-pre-line">{current.report.findings}</p>
						<p class="mt-2 text-sm"><strong>Kesan:</strong> {current.report.impression}</p>
						<p class="mt-2 text-xs text-muted-foreground">
							{current.report.reporter_name}, {formatDateTime(current.report.reported_at)}
							{current.report.addendum_reason
								? ` · Adendum: ${current.report.addendum_reason}`
								: ''}
						</p>
						{#each current.earlier_reports as r (r.reported_at)}
							<details class="mt-2 text-xs text-muted-foreground print:hidden">
								<summary>Ekspertise sebelumnya, {formatDateTime(r.reported_at)}</summary>
								<p class="whitespace-pre-line">{r.findings}</p>
								<p>Kesan: {r.impression}</p>
							</details>
						{/each}
					</Card>
				{/if}

				{#if ['performed', 'reported'].includes(current.status) && can.report}
					<div class="print:hidden">
						<Button onclick={() => openDialog('report')}>
							{current.status === 'reported' ? 'Tambah adendum' : 'Tulis ekspertise'}
						</Button>
					</div>
				{/if}

				<div class="flex flex-wrap items-end gap-3 print:hidden">
					{#if current.status === 'reported'}
						<Button variant="outline" onclick={() => window.print()}>Cetak ekspertise</Button>
					{/if}
					{#if ['ordered', 'performed'].includes(current.status) && can.perform}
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
					Pilih permintaan di daftar untuk mengerjakan atau menulis ekspertise.
				</p>
			{/if}
		</section>
	</div>
{:else}
	<Card
		title="Penampil PACS"
		description="Alamat penampil gambar dengan {'{accession}'} atau {'{study_uid}'}, misalnya http://pacs.rs.local/viewer?accession={'{accession}'}"
	>
		<form class="flex flex-wrap items-end gap-3" onsubmit={saveViewer} novalidate>
			<Field label="Alamat penampil" id="viewer">
				<Input id="viewer" bind:value={viewerUrl} class="min-w-96" />
			</Field>
			<Button type="submit">{t('action.save')}</Button>
		</form>
	</Card>
	<div><Button onclick={() => startExam()}>Tambah pemeriksaan</Button></div>
	<Card>
		<DataTable
			columns={['Kode', 'Pemeriksaan', 'Modalitas', 'Bagian tubuh', 'Status', '']}
			rows={exams}
		>
			{#snippet row(x)}
				<td class="px-3 py-2 font-mono text-xs">{x.code}</td>
				<td class="px-3 py-2">{x.name}</td>
				<td class="px-3 py-2">{t(`modality.${x.modality}`)}</td>
				<td class="px-3 py-2">{x.body_part ?? '-'}</td>
				<td class="px-3 py-2">
					<Badge tone={x.is_active ? 'success' : 'neutral'}>
						{x.is_active ? 'Aktif' : 'Nonaktif'}
					</Badge>
				</td>
				<td class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => startExam(x)}>Ubah</Button>
				</td>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Dialog
	open={dialog === 'perform'}
	title="Pemeriksaan dikerjakan"
	description={current ? `${current.patient_name} · ${current.exam_name}` : undefined}
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={savePerform} novalidate>
		<Field label="Study Instance UID (opsional)" id="uid">
			<Input id="uid" bind:value={perform.study_instance_uid} placeholder="1.2.840..." />
		</Field>
		<Field label="Catatan" id="perform-note">
			<Input id="perform-note" bind:value={perform.note} placeholder="Kontras, posisi, kendala" />
		</Field>
		<FormActions label="Tandai sudah dikerjakan" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'report'}
	title={current?.status === 'reported' ? 'Adendum ekspertise' : 'Tulis ekspertise'}
	description={current ? `${current.patient_name} · ${current.exam_name}` : undefined}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveReport} novalidate>
		<Field label="Temuan" id="findings">
			<Textarea id="findings" bind:value={report.findings} rows={6} />
		</Field>
		<Field label="Kesan" id="impression">
			<Textarea id="impression" bind:value={report.impression} rows={2} />
		</Field>
		{#if current?.status === 'reported'}
			<Field label="Alasan adendum" id="addendum">
				<Input id="addendum" bind:value={report.addendum_reason} />
			</Field>
		{/if}
		<FormActions
			label={current?.status === 'reported' ? 'Simpan adendum' : 'Rilis ekspertise'}
			loading={busy}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'exam'}
	title={examEdit ? 'Ubah pemeriksaan' : 'Tambah pemeriksaan'}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveExam} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="e-code">
				<Input id="e-code" bind:value={exam.code} disabled={!!examEdit} />
			</Field>
			<Field label="Nama" id="e-name"><Input id="e-name" bind:value={exam.name} /></Field>
			<Field label="Modalitas" id="e-modality">
				<Select id="e-modality" bind:value={exam.modality}>
					{#each modalities as m (m)}<option value={m}>{t(`modality.${m}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Bagian tubuh" id="e-body">
				<Input id="e-body" bind:value={exam.body_part} />
			</Field>
			<Field label="Kode LOINC" id="e-loinc">
				<Input id="e-loinc" bind:value={exam.loinc_code} />
			</Field>
			<Field label="Tarif" id="e-tariff">
				<Select id="e-tariff" bind:value={exam.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<FormActions
			label={examEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
