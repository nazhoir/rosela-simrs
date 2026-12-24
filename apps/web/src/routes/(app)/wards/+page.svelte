<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Rooms and beds of the wards, and the daily tariff of each care class.
     A ward's admission fee and doctors' visit (visite) are chosen on the
     Tarif page, as the registration and consultation tariff of the ward. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	type Room = Schemas['Room'];
	const facility_id = session.facilityId!;
	const classes: Schemas['CareClass'][] = [
		'vvip',
		'vip',
		'class_1',
		'class_2',
		'class_3',
		'icu',
		'iccu',
		'nicu',
		'picu',
		'hcu',
		'isolation'
	];
	let wards = $state<Schemas['Unit'][]>([]);
	let rooms = $state<Room[]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let classTariffs = $state<Schemas['ClassTariff'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let form = $state({
		unit_id: '',
		code: '',
		name: '',
		care_class: 'class_3' as Schemas['CareClass'],
		sex: 'mixed' as Schemas['RoomSex'],
		beds: 'A, B'
	});
	let editing = $state<{
		id: string;
		name: string;
		care_class: Schemas['CareClass'];
		sex: Schemas['RoomSex'];
		is_active: boolean;
	} | null>(null);
	let newBed = $state<Record<string, string>>({});

	async function load() {
		const [u, r, tf, ct] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/inpatient/rooms', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/inpatient/class-tariffs', {
				params: { path: { facility_id } }
			})
		]);
		wards = (u.data?.items ?? []).filter((x) => x.kind === 'inpatient' && x.is_active);
		form.unit_id ||= wards[0]?.id ?? '';
		rooms = r.data?.items ?? [];
		tariffs = (tf.data?.items ?? []).filter((x) => x.is_active);
		classTariffs = ct.data?.items ?? [];
		if (r.error) failure = errorText(r.error);
	}
	onMount(load);

	async function create(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/inpatient/rooms', {
			params: { path: { facility_id } },
			body: {
				...form,
				beds: form.beds
					.split(',')
					.map((b) => b.trim())
					.filter(Boolean)
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			form = { ...form, code: '', name: '' };
			await load();
		}
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		const { id, ...body } = editing;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}', {
			params: { path: { facility_id, room_id: id } },
			body
		});
		if (error) failure = errorText(error);
		else {
			failure = null;
			editing = null;
			await load();
		}
	}

	async function addBed(room: Room) {
		const code = (newBed[room.id] ?? '').trim();
		if (!code) return;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/inpatient/rooms/{room_id}/beds',
			{ params: { path: { facility_id, room_id: room.id } }, body: { code } }
		);
		if (error) failure = errorText(error);
		else {
			newBed[room.id] = '';
			await load();
		}
	}

	async function bed(b: Schemas['Bed'], body: Schemas['BedUpdate']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/inpatient/beds/{bed_id}', {
			params: { path: { facility_id, bed_id: b.id } },
			body
		});
		if (error) failure = errorText(error);
		await load();
	}

	async function setClassTariff(c: Schemas['ClassTariff'], tariff_id: string) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/inpatient/class-tariffs/{care_class}',
			{
				params: { path: { facility_id, care_class: c.care_class } },
				body: { tariff_id: tariff_id || undefined }
			}
		);
		if (data) classTariffs = data.items;
		else failure = errorText(error);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.wards')}</h1>
	<p class="text-sm text-muted-foreground">
		Bangsal adalah unit berjenis Rawat inap. Biaya administrasi dan visite dokter tiap bangsal
		dipilih di halaman <a class="text-primary underline" href={resolve('/(app)/tariffs')}>Tarif</a> sebagai
		tarif pendaftaran dan konsultasinya.
	</p>
</div>

<FormError message={failure} />

<div class="flex flex-wrap items-start gap-4">
	<section class="grid min-w-0 flex-[3_1_520px] gap-4">
		{#if wards.length > 0}
			<Card title="Tambah kamar">
				<form class="grid gap-3 sm:grid-cols-3 sm:items-end" onsubmit={create}>
					<Field label="Bangsal" id="ward">
						<Select id="ward" bind:value={form.unit_id}>
							{#each wards as w (w.id)}<option value={w.id}>{w.name}</option>{/each}
						</Select>
					</Field>
					<Field label="Kode" id="code"><Input id="code" bind:value={form.code} /></Field>
					<Field label="Nama" id="name"><Input id="name" bind:value={form.name} /></Field>
					<Field label="Kelas" id="class">
						<Select id="class" bind:value={form.care_class}>
							{#each classes as c (c)}<option value={c}>{t(`care_class.${c}`)}</option>{/each}
						</Select>
					</Field>
					<Field label="Untuk pasien" id="sex">
						<Select id="sex" bind:value={form.sex}>
							{#each ['mixed', 'male', 'female'] as s (s)}<option value={s}>
									{t(`room_sex.${s}`)}
								</option>{/each}
						</Select>
					</Field>
					<Field label="Kode tempat tidur, dipisah koma" id="beds">
						<Input id="beds" bind:value={form.beds} />
					</Field>
					<div><Button type="submit" loading={busy}>Tambah kamar</Button></div>
				</form>
			</Card>
		{:else}
			<Card>
				<p class="text-sm text-muted-foreground">
					Belum ada bangsal. Tambahkan unit berjenis Rawat inap di menu Unit.
				</p>
			</Card>
		{/if}

		{#each rooms as r (r.id)}
			<Card>
				{#if editing?.id === r.id}
					<form class="grid gap-3 sm:grid-cols-2" onsubmit={save}>
						<Field label="Nama" id="e-name"><Input id="e-name" bind:value={editing.name} /></Field>
						<Field label="Kelas" id="e-class">
							<Select id="e-class" bind:value={editing.care_class}>
								{#each classes as c (c)}<option value={c}>{t(`care_class.${c}`)}</option>{/each}
							</Select>
						</Field>
						<Field label="Untuk pasien" id="e-sex">
							<Select id="e-sex" bind:value={editing.sex}>
								{#each ['mixed', 'male', 'female'] as s (s)}<option value={s}>
										{t(`room_sex.${s}`)}
									</option>{/each}
							</Select>
						</Field>
						<label class="flex items-center gap-2 text-sm">
							<input type="checkbox" bind:checked={editing.is_active} /> Kamar dipakai
						</label>
						<div class="flex gap-2">
							<Button type="submit" size="sm">Simpan</Button>
							<Button size="sm" variant="ghost" onclick={() => (editing = null)}>Batal</Button>
						</div>
					</form>
				{:else}
					<div class="flex flex-wrap items-start justify-between gap-2">
						<div>
							<p class="font-semibold">
								{r.name} <span class="font-mono text-xs text-muted-foreground">{r.code}</span>
							</p>
							<p class="text-sm text-muted-foreground">
								{r.unit_name} · {t(`care_class.${r.care_class}`)} · {t(`room_sex.${r.sex}`)}
								{r.is_active ? '' : '· tidak dipakai'}
							</p>
						</div>
						<Button
							size="sm"
							variant="outline"
							onclick={() =>
								(editing = {
									id: r.id,
									name: r.name,
									care_class: r.care_class,
									sex: r.sex,
									is_active: r.is_active
								})}
						>
							Ubah
						</Button>
					</div>
				{/if}
				<ul class="mt-3 flex flex-wrap gap-2">
					{#each r.beds as b (b.id)}
						<li class="flex items-center gap-1.5 rounded-md border px-2 py-1 text-sm">
							<span class="font-mono font-semibold">{b.code}</span>
							<Badge
								tone={b.status === 'available'
									? 'success'
									: b.status === 'occupied'
										? 'primary'
										: 'neutral'}
							>
								{b.is_active ? t(`bed.status.${b.status}`) : 'Nonaktif'}
							</Badge>
							{#if b.status !== 'occupied'}
								<Button
									size="sm"
									variant="ghost"
									onclick={() => bed(b, { is_active: !b.is_active })}
								>
									{b.is_active ? 'Nonaktifkan' : 'Aktifkan'}
								</Button>
								{#if b.is_active && b.status !== 'maintenance'}
									<Button
										size="sm"
										variant="ghost"
										onclick={() => bed(b, { status: 'maintenance' })}
									>
										Perbaikan
									</Button>
								{:else if b.is_active}
									<Button size="sm" variant="ghost" onclick={() => bed(b, { status: 'available' })}>
										Siap dipakai
									</Button>
								{/if}
							{/if}
						</li>
					{/each}
					<li class="flex items-center gap-1.5">
						<Input class="w-20" aria-label="Kode tempat tidur baru" bind:value={newBed[r.id]} />
						<Button size="sm" variant="outline" onclick={() => addBed(r)}>Tambah</Button>
					</li>
				</ul>
			</Card>
		{/each}
	</section>

	<aside class="grid min-w-64 flex-[1_1_300px] gap-4">
		<Card
			title="Tarif kamar per hari"
			description="Dihitung per malam di tempat tidur, minimal satu hari per rawat inap."
		>
			<ul class="grid gap-2 text-sm">
				{#each classTariffs as c (c.care_class)}
					<li class="grid gap-1">
						<span class="font-medium">{t(`care_class.${c.care_class}`)}</span>
						<Select
							aria-label={`Tarif ${t(`care_class.${c.care_class}`)}`}
							value={c.tariff_id ?? ''}
							onchange={(e) => setClassTariff(c, (e.currentTarget as HTMLSelectElement).value)}
						>
							<option value="">Tidak ditagih</option>
							{#each tariffs as tf (tf.id)}
								<option value={tf.id}>{tf.name} · {formatRupiah(tf.amount)}</option>
							{/each}
						</Select>
					</li>
				{/each}
			</ul>
		</Card>
	</aside>
</div>
