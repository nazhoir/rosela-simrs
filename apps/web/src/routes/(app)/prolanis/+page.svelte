<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Group activities of the chronic disease programme (Prolanis), kept at
     PCare and here. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import BpjsSelect from '#lib/components/bpjs-select.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Activity = Schemas['PcareActivity'];
	const facility_id = session.facilityId!;
	const clubKinds: Schemas['ClubKind'][] = ['diabetes', 'hypertension'];
	const activityKinds: Schemas['ActivityKind'][] = ['exercise', 'education', 'both'];

	let activities = $state<Activity[]>([]);
	let from = $state(today().slice(0, 8) + '01');
	let to = $state(today());
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);
	let removing = $state<Activity | null>(null);
	let cards = $state<Record<string, string>>({});
	const empty = {
		club_kind: 'diabetes' as Schemas['ClubKind'],
		club_code: '',
		club_name: '',
		kind: 'education' as Schemas['ActivityKind'],
		held_on: today(),
		topic: '',
		speaker: '',
		location: '',
		note: '',
		cost: ''
	};
	let form = $state({ ...empty });

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/activities', {
			params: { path: { facility_id }, query: { from, to } }
		});
		activities = data?.items ?? [];
		failure = error ? errorText(error) : null;
	}
	onMount(load);

	async function create(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/bpjs/activities', {
			params: { path: { facility_id } },
			body: { ...form, note: given(form.note), cost: given(form.cost) }
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = null;
		adding = false;
		activities = [data, ...activities];
	}

	async function remove() {
		busy = true;
		const { error } = await api.DELETE(
			'/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}',
			{ params: { path: { facility_id, activity_id: removing!.id } } }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		activities = activities.filter((x) => x.id !== removing!.id);
		removing = null;
	}

	function took(data: Activity | undefined, error: Parameters<typeof errorText>[0] | undefined) {
		if (data) activities = activities.map((x) => (x.id === data.id ? data : x));
		failure = error ? errorText(error) : null;
		return !!data;
	}

	async function join(e: SubmitEvent, a: Activity) {
		e.preventDefault();
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}/participants',
			{
				params: { path: { facility_id, activity_id: a.id } },
				body: { card_number: cards[a.id] ?? '' }
			}
		);
		if (took(data, error)) cards[a.id] = '';
	}

	async function leave(a: Activity, card_number: string) {
		const { data, error } = await api.DELETE(
			'/api/v1/facilities/{facility_id}/bpjs/activities/{activity_id}/participants/{card_number}',
			{ params: { path: { facility_id, activity_id: a.id, card_number } } }
		);
		took(data, error);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.prolanis')}</h1>
		<p class="text-sm text-muted-foreground">
			Senam dan penyuluhan kelompok peserta diabetes dan hipertensi, tercatat juga di PCare.
		</p>
	</div>
	<Button
		onclick={() => {
			form = { ...empty };
			failure = null;
			adding = true;
		}}
	>
		Catat kegiatan
	</Button>
</div>

<form
	class="flex flex-wrap items-end gap-3"
	onsubmit={(e) => {
		e.preventDefault();
		void load();
	}}
>
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	<Button type="submit" variant="outline">Tampilkan</Button>
</form>
<FormError message={adding || removing ? null : failure} />

{#each activities as a (a.id)}
	<Card
		title={a.topic}
		description="{formatDate(a.held_on)} · {t(`bpjs.activity_kind.${a.kind}`)} · {a.club_name}"
		contentClass="grid gap-3"
	>
		{#snippet actions()}
			<Button
				size="sm"
				variant="ghost"
				onclick={() => {
					failure = null;
					removing = a;
				}}
			>
				Hapus
			</Button>
		{/snippet}
		<p class="text-sm">
			{a.speaker} di {a.location}, biaya {formatRupiah(a.cost)}
			{#if a.note}<br />{a.note}{/if}
		</p>
		<ul class="grid gap-1 text-sm">
			{#each a.participants as p (p.card_number)}
				<li class="flex flex-wrap items-center gap-2">
					{p.full_name}
					<span class="font-mono text-xs text-muted-foreground">{p.card_number}</span>
					<Button size="sm" variant="ghost" onclick={() => leave(a, p.card_number)}>
						Keluarkan
					</Button>
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada peserta.</li>
			{/each}
		</ul>
		<form class="flex flex-wrap items-end gap-2" onsubmit={(e) => join(e, a)}>
			<Field label="Tambah peserta (no. kartu BPJS)" id="card-{a.id}">
				<Input id="card-{a.id}" inputmode="numeric" bind:value={cards[a.id]} />
			</Field>
			<Button type="submit" variant="outline" disabled={!cards[a.id]?.trim()}>Tambah</Button>
		</form>
	</Card>
{:else}
	<p class="text-sm text-muted-foreground">Belum ada kegiatan di rentang ini.</p>
{/each}

<Dialog
	open={adding}
	title="Catat kegiatan kelompok"
	size="lg"
	error={failure}
	onclose={() => (adding = false)}
>
	<form class="grid gap-3" onsubmit={create}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Kelompok" id="club-kind">
				<Select id="club-kind" bind:value={form.club_kind} onchange={() => (form.club_code = '')}>
					{#each clubKinds as k (k)}<option value={k}>{t(`bpjs.club.${k}`)}</option>{/each}
				</Select>
			</Field>
			<BpjsSelect
				id="club"
				label="Klub"
				lookup="pcare_clubs"
				query={{ club: form.club_kind === 'diabetes' ? '01' : '02' }}
				bind:value={form.club_code}
				onpick={(x) => (form.club_name = x?.name || x?.code || '')}
			/>
			<Field label="Kegiatan" id="activity-kind">
				<Select id="activity-kind" bind:value={form.kind}>
					{#each activityKinds as k (k)}
						<option value={k}>{t(`bpjs.activity_kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Tanggal" id="held">
				<Input id="held" type="date" bind:value={form.held_on} />
			</Field>
			<Field label="Materi" id="topic"><Input id="topic" bind:value={form.topic} /></Field>
			<Field label="Pembicara" id="speaker">
				<Input id="speaker" bind:value={form.speaker} />
			</Field>
			<Field label="Lokasi" id="location">
				<Input id="location" bind:value={form.location} />
			</Field>
			<Field label="Biaya (opsional)" id="cost">
				<Input id="cost" inputmode="decimal" bind:value={form.cost} />
			</Field>
		</div>
		<Field label="Keterangan (opsional)" id="note">
			<Textarea id="note" rows={2} bind:value={form.note} />
		</Field>
		<FormActions
			loading={busy}
			disabled={!form.club_code || !form.topic || !form.speaker || !form.location}
			oncancel={() => (adding = false)}
		/>
	</form>
</Dialog>

<Dialog
	open={!!removing}
	title="Hapus kegiatan"
	description="Kegiatan {removing?.topic ?? ''} dan daftar pesertanya dihapus di PCare dan di sini."
	error={failure}
	onclose={() => (removing = null)}
>
	<form
		onsubmit={(e) => {
			e.preventDefault();
			void remove();
		}}
	>
		<FormActions label="Hapus" loading={busy} oncancel={() => (removing = null)} />
	</form>
</Dialog>
