<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Donations: their tests, and what each was made into. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { toggle } from '#lib/forms.js';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groupText } from './blood.js';

	type Donation = Schemas['Donation'];
	const facility_id = session.facilityId!;
	const statuses = ['collected', 'cleared', 'separated', 'rejected'] as const;
	const tones = {
		collected: 'neutral',
		cleared: 'primary',
		separated: 'success',
		rejected: 'danger'
	} as const;
	const testNames = ['hiv', 'hbsag', 'hcv', 'syphilis', 'malaria'] as const;
	const results = ['pending', 'negative', 'reactive'] as const;
	const parts = { single: 1, double: 2, triple: 3, quadruple: 4 } as const;

	let status = $state<Schemas['DonationStatus'] | ''>('');
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Donation[]>([]);
	let components = $state<Schemas['BloodComponent'][]>([]);
	let testing = $state<Donation | null>(null);
	let tests = $state<Schemas['DonationTests'] | null>(null);
	let separating = $state<Donation | null>(null);
	let chosen = $state<string[]>([]);
	let rejecting = $state<Donation | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/blood/donations', {
			params: { path: { facility_id }, query: { status: status || undefined, from, to } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/blood/components', {
				params: { path: { facility_id } }
			})
			.then(({ data }) => (components = data?.items.filter((c) => c.is_active) ?? []));
	});

	async function finish(error: unknown) {
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		testing = null;
		separating = null;
		await load();
	}

	async function saveTests(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/tests',
			{ params: { path: { facility_id, donation_id: testing!.id } }, body: tests! }
		);
		await finish(error);
	}

	async function separate(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/bags',
			{
				params: { path: { facility_id, donation_id: separating!.id } },
				body: { component_ids: chosen }
			}
		);
		await finish(error);
	}

	async function reject(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/blood/donations/{donation_id}/reject',
			{ params: { path: { facility_id, donation_id: rejecting!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

{#if !testing && !separating}<FormError message={failure} />{/if}
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Semua</option>
				{#each statuses as s (s)}<option value={s}>{t(`blood.status.${s}`)}</option>{/each}
			</Select>
		</Field>
		<p class="pb-2 text-sm text-muted-foreground">Donasi baru dicatat dari daftar pendonor.</p>
	</div>
	<DataTable
		columns={['Nomor', 'Pendonor', 'Golongan', 'Kantong', 'Status', '']}
		{rows}
		empty="Belum ada donasi pada periode ini."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{d.number}</p>
				<p class="text-xs text-muted-foreground">{formatDate(d.donated_on)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{d.donor_name}
				<p class="text-xs text-muted-foreground">
					{t(`blood.donation.${d.kind}`)}{d.place ? ` · ${d.place}` : ''}
				</p>
				{#if d.exception}<p class="text-xs">Izin dokter: {d.exception}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold">{groupText(d)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`blood.bag_kind.${d.bag_kind}`)}, {d.volume_ml} mL
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tones[d.status]}>{t(`blood.status.${d.status}`)}</Badge>
				{#if d.reject_reason}
					<p class="text-xs text-muted-foreground">{d.reject_reason}</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if d.status === 'collected' || d.status === 'cleared'}
					<div class="flex flex-wrap justify-end gap-1">
						{#if d.status === 'cleared'}
							<Button
								size="sm"
								onclick={() => {
									separating = d;
									chosen = [];
									failure = null;
								}}
							>
								Pisahkan
							</Button>
						{/if}
						<Button
							size="sm"
							variant="outline"
							onclick={() => {
								testing = d;
								tests = { ...d.tests };
								failure = null;
							}}
						>
							Uji saring
						</Button>
						<Button size="sm" variant="ghost" onclick={() => (rejecting = d)}>Tolak</Button>
					</div>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if testing && tests}
	<Dialog
		open
		title="Uji saring"
		description={`Donasi ${testing.number}. Bila ada yang reaktif, donasi ditolak dan pendonor ditangguhkan.`}
		error={failure}
		onclose={() => (testing = null)}
	>
		<form class="grid gap-4 sm:grid-cols-2" onsubmit={saveTests}>
			{#each testNames as name (name)}
				<Field
					label={t(`blood.test.${name}`)}
					id={name}
					hint={name === 'malaria' ? 'Untuk daerah endemis.' : undefined}
				>
					<Select id={name} bind:value={tests[name]}>
						{#each results as r (r)}<option value={r}>{t(`blood.result.${r}`)}</option>{/each}
					</Select>
				</Field>
			{/each}
			<div class="sm:col-span-2">
				<FormActions label="Simpan hasil" loading={busy} oncancel={() => (testing = null)} />
			</div>
		</form>
	</Dialog>
{/if}

{#if separating}
	<Dialog
		open
		title="Pisahkan komponen"
		description={`Donasi ${separating.number}, paling banyak ${parts[separating.bag_kind]} komponen.`}
		error={failure}
		onclose={() => (separating = null)}
	>
		<form class="grid gap-3" onsubmit={separate}>
			{#each components as c (c.id)}
				<label class="flex items-center gap-2 text-sm">
					<Checkbox
						checked={chosen.includes(c.id)}
						disabled={!chosen.includes(c.id) && chosen.length >= parts[separating.bag_kind]}
						onCheckedChange={(on) => (chosen = toggle(chosen, c.id, on === true))}
					/>
					{c.name} <span class="text-muted-foreground">tahan {c.shelf_days} hari</span>
				</label>
			{:else}
				<p class="text-sm">Belum ada komponen. Isi dulu di tab Komponen.</p>
			{/each}
			<FormActions
				label="Masukkan ke stok"
				loading={busy}
				disabled={!chosen.length}
				oncancel={() => (separating = null)}
			/>
		</form>
	</Dialog>
{/if}

{#if rejecting}
	<ReasonDialog
		title="Tolak donasi"
		description={`Donasi ${rejecting.number} tidak akan masuk stok.`}
		label="Tolak donasi"
		act={reject}
		onclose={() => (rejecting = null)}
	/>
{/if}
