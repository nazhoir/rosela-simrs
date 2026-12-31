<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The register of referrals, from and to other facilities. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import ReferralDialog from '#lib/components/referral-dialog.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import SisruteIncoming from './sisrute-incoming.svelte';
	import SisruteOfficer, { type Officer } from './sisrute-officer.svelte';
	import SisruteSend from './sisrute-send.svelte';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['PatientReferral'][]>([]);
	let visits = $state<Schemas['Visit'][]>([]);
	let from = $state(monthStart());
	let to = $state(today());
	let direction = $state<Schemas['ReferralDirection'] | ''>('');
	let failure = $state<string | null>(null);
	let picking = $state<Schemas['ReferralDirection'] | null>(null);
	let find = $state('');
	let chosen = $state<Schemas['Visit'] | null>(null);
	let voiding = $state<Schemas['PatientReferral'] | null>(null);
	let view = $state<'register' | 'sisrute'>('register');
	let sisrute = $state<Schemas['SisruteSentList']>({ enabled: false, items: [] });
	let sending = $state<Schemas['PatientReferral'] | null>(null);
	let recalling = $state<Schemas['PatientReferral'] | null>(null);
	const sent = $derived(new Map(sisrute.items.map((s) => [s.referral_id, s])));

	const matches = $derived(
		visits
			.filter((v) => `${v.patient_name} ${v.mrn}`.toLowerCase().includes(find.trim().toLowerCase()))
			.slice(0, 12)
	);

	async function load() {
		const [{ data, error }, there] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/referrals', {
				params: { path: { facility_id }, query: { from, to, direction: direction || undefined } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/sisrute/sent', {
				params: { path: { facility_id }, query: { from, to } }
			})
		]);
		if (there.data) sisrute = there.data;
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void [from, to, direction];
		void load();
	});

	async function pick(d: Schemas['ReferralDirection']) {
		picking = d;
		find = '';
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/visits', {
			params: { path: { facility_id }, query: {} }
		});
		visits = (data?.items ?? []).filter((v) => v.status !== 'cancelled');
		if (error) failure = errorText(error);
	}

	async function recall(o: Officer) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/referrals/{referral_id}/sisrute/cancel',
			{ params: { path: { facility_id, referral_id: recalling!.id } }, body: o }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}

	async function takeBack(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/referrals/{referral_id}/void',
			{ params: { path: { facility_id, referral_id: voiding!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.referrals')}</h1>
		<p class="text-sm text-muted-foreground">
			Pasien yang datang dengan surat rujukan dan pasien yang dirujuk ke fasilitas lain.
		</p>
	</div>
	<div class="flex flex-wrap gap-2">
		<Button variant="outline" onclick={() => pick('out')}>Rujukan keluar</Button>
		<Button onclick={() => pick('in')}>Rujukan masuk</Button>
	</div>
</div>

<FormError message={failure} />

{#if sisrute.enabled}
	<ViewSwitch
		bind:value={view}
		views={[
			['register', 'Buku rujukan'],
			['sisrute', 'Masuk dari Sisrute']
		]}
		label="Tampilan"
	/>
{/if}

{#if view === 'sisrute'}
	<SisruteIncoming />
{:else}
	<Card>
		<div class="mb-3 grid gap-3 sm:grid-cols-3">
			<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
			<Field label="Arah" id="direction">
				<Select id="direction" bind:value={direction}>
					<option value="">Semua</option>
					<option value="in">{t('visit.referral.direction.in')}</option>
					<option value="out">{t('visit.referral.direction.out')}</option>
				</Select>
			</Field>
		</div>
		<DataTable
			columns={['Tanggal', 'Pasien', 'Arah', 'Fasilitas lain', 'Diagnosis', '']}
			rows={items}
			empty="Belum ada rujukan pada tanggal ini."
		>
			{#snippet row(r)}
				<Table.Cell class="px-3 py-2">
					{formatDate(r.referred_on)}
					{#if r.number}
						<span class="block font-mono text-xs text-muted-foreground">{r.number}</span>
					{/if}
					{#if sent.has(r.id)}
						<span class="block text-xs text-muted-foreground">
							Sisrute {sent.get(r.id)?.number}{sent.get(r.id)?.cancelled_at ? ', dibatalkan' : ''}
						</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{r.patient_name}
					<span class="block text-xs text-muted-foreground">{r.mrn} · {r.unit_name}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Badge tone={r.direction === 'in' ? 'primary' : 'neutral'}>
						{t(`visit.referral.direction.${r.direction}`)}
					</Badge>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{r.other_facility}
					<span class="block text-xs text-muted-foreground">
						{[r.other_doctor, r.transport ? t(`visit.referral.transport.${r.transport}`) : null]
							.filter(Boolean)
							.join(' · ')}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{r.diagnosis}
					<span class="block text-xs text-muted-foreground">
						{t(`visit.referral.kind.${r.kind}`)}{r.reason ? ` · ${r.reason}` : ''}
					</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					{#if sisrute.enabled && r.direction === 'out'}
						{#if sent.has(r.id) && !sent.get(r.id)!.cancelled_at}
							<Button size="sm" variant="ghost" onclick={() => (recalling = r)}>
								Batalkan di Sisrute
							</Button>
						{:else}
							<Button size="sm" variant="outline" onclick={() => (sending = r)}>
								Kirim ke Sisrute
							</Button>
						{/if}
					{/if}
					<Button size="sm" variant="ghost" onclick={() => (voiding = r)}>Hapus</Button>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Dialog
	open={picking !== null && chosen === null}
	title="Pilih kunjungan hari ini"
	description="Untuk kunjungan hari lain, buka dari halaman pemeriksaannya."
	onclose={() => (picking = null)}
>
	<div class="grid gap-3">
		<Field label="Nama atau No. RM" id="find">
			<Input id="find" bind:value={find} autocomplete="off" />
		</Field>
		<ul class="grid gap-1">
			{#each matches as v (v.id)}
				<li>
					<Button
						variant="ghost"
						class="h-auto w-full justify-start py-2 text-left whitespace-normal"
						onclick={() => (chosen = v)}
					>
						<span><strong>{v.patient_name}</strong> · {v.mrn} · {v.unit_name}</span>
					</Button>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Tidak ada kunjungan yang cocok.</li>
			{/each}
		</ul>
	</div>
</Dialog>

{#if chosen && picking}
	<ReferralDialog
		visitId={chosen.id}
		direction={picking}
		patientName="{chosen.patient_name} · {chosen.mrn}"
		onclose={() => {
			chosen = null;
			picking = null;
		}}
		onsaved={() => {
			chosen = null;
			picking = null;
			void load();
		}}
	/>
{/if}
{#if sending}
	<SisruteSend
		referral={sending}
		onclose={() => (sending = null)}
		onsent={() => {
			sending = null;
			void load();
		}}
	/>
{/if}
{#if recalling}
	<SisruteOfficer
		title="Batalkan di Sisrute"
		description="{recalling.patient_name} ke {recalling.other_facility}. Catatan rujukan di sini tetap ada."
		label="Batalkan"
		act={recall}
		onclose={() => (recalling = null)}
	/>
{/if}
{#if voiding}
	<ReasonDialog
		title="Hapus rujukan"
		description="Untuk rujukan yang salah dicatat. Alasannya tersimpan."
		label="Hapus rujukan"
		act={takeBack}
		onclose={() => (voiding = null)}
	/>
{/if}
