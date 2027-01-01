<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The archive of letters that came in and went out. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadBlob } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import LetterDialog from './letter-dialog.svelte';

	type Row = Schemas['Letter'];
	const facility_id = session.facilityId!;
	const manages = session.can('office.letter.manage');
	const views = [
		['incoming', 'Surat masuk'],
		['outgoing', 'Surat keluar']
	] as const;
	const tones = { new: 'neutral', in_progress: 'primary', done: 'success' } as const;
	let direction = $state<Schemas['LetterDirection']>('incoming');
	let q = $state('');
	let from = $state(monthStart());
	let to = $state(today());
	let unanswered = $state(false);
	let rows = $state<Row[]>([]);
	let editing = $state<Row | 'new' | null>(null);
	let removing = $state<Row | null>(null);
	let failure = $state<string | null>(null);

	async function load() {
		const word = given(q);
		// A word or an answer owed is looked for in all years.
		const period = word || unanswered ? {} : { from, to };
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/letters', {
			params: {
				path: { facility_id },
				query: { direction, q: word, unanswered: unanswered || undefined, ...period }
			}
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	async function open(l: Row) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/letters/{letter_id}/scan',
			{ params: { path: { facility_id, letter_id: l.id } }, parseAs: 'blob' }
		);
		failure = data ? null : errorText(error);
		if (!data) return;
		const ending = l.media_type === 'application/pdf' ? 'pdf' : l.media_type?.split('/')[1];
		downloadBlob(`${l.number}.${ending}`, data as Blob);
	}

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/letters/{letter_id}/remove',
			{ params: { path: { facility_id, letter_id: removing!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}

	const where = (l: Row) => [l.room, l.cabinet, l.shelf, l.folder].filter(Boolean).join(', ');
	const owed = (l: Row) => l.reply_by != null && l.replied_on == null;
</script>

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.letters')}</h1>
		<p class="text-sm text-muted-foreground">
			Surat masuk dan keluar dengan tempat simpan, batas balas, dan hasil pindaiannya.
		</p>
	</div>
	{#if manages}<Button onclick={() => (editing = 'new')}>Catat surat</Button>{/if}
</div>
<ViewSwitch {views} bind:value={direction} label="Arah surat" />
<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Nomor, nama, perihal atau klasifikasi" id="q">
			<Input id="q" bind:value={q} />
		</Field>
		<Field label="Dari" id="from">
			<Input id="from" type="date" bind:value={from} disabled={!!q || unanswered} />
		</Field>
		<Field label="Sampai" id="to">
			<Input id="to" type="date" bind:value={to} disabled={!!q || unanswered} />
		</Field>
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={unanswered} /> Belum dibalas
		</label>
	</div>
	<DataTable
		columns={[
			'Agenda',
			direction === 'incoming' ? 'Dari' : 'Kepada',
			'Perihal',
			'Balasan',
			'Tempat simpan',
			''
		]}
		{rows}
		empty="Tidak ada surat."
	>
		{#snippet row(l)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{l.number}</p>
				<p class="text-xs text-muted-foreground">{formatDate(l.handled_on)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{l.direction === 'incoming' ? l.sender : l.recipient}
				<p class="text-xs text-muted-foreground">{l.letter_no}, {formatDate(l.letter_on)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{l.subject}
				<p class="flex flex-wrap gap-1 pt-1">
					<Badge tone={tones[l.status]}>{t(`office.status.${l.status}`)}</Badge>
					{#if l.urgency !== 'normal'}
						<Badge tone="danger">{t(`office.urgency.${l.urgency}`)}</Badge>
					{/if}
					{#if l.secrecy !== 'ordinary'}<Badge>{t(`office.secrecy.${l.secrecy}`)}</Badge>{/if}
					{#if l.classification}<Badge>{l.classification}</Badge>{/if}
				</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if l.replied_on}
					Dibalas {formatDate(l.replied_on)}
					{#if l.reply_number}<p class="text-xs">{l.reply_number}</p>{/if}
				{:else if owed(l)}
					<Badge tone={l.reply_by! < today() ? 'danger' : 'primary'}>
						Paling lambat {formatDate(l.reply_by!)}
					</Badge>
				{:else}-{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{where(l) || '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<div class="flex flex-wrap justify-end gap-1">
					{#if l.media_type}
						<Button size="sm" variant="outline" onclick={() => open(l)}>Unduh</Button>
					{/if}
					{#if manages}
						<Button size="sm" variant="ghost" onclick={() => (editing = l)}>Ubah</Button>
						<Button size="sm" variant="ghost" onclick={() => (removing = l)}>Hapus</Button>
					{/if}
				</div>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if editing}
	<LetterDialog
		letter={editing === 'new' ? null : editing}
		{direction}
		onclose={() => (editing = null)}
		saved={load}
	/>
{/if}
{#if removing}
	<ReasonDialog
		title="Hapus surat"
		description={`${removing.number}, ${removing.subject}. Alasannya tersimpan di log audit.`}
		label="Hapus surat"
		act={remove}
		onclose={() => (removing = null)}
	/>
{/if}
