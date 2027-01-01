<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Takes in bags from another blood centre. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { inDays } from './blood.js';
	import GroupFields from './group-fields.svelte';

	let { onclose, saved }: { onclose: () => void; saved: () => void } = $props();

	const facility_id = session.facilityId!;
	let components = $state<Schemas['BloodComponent'][]>([]);
	let source = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let next = 0;
	const blank = () => ({
		key: next++,
		number: '',
		component_id: '',
		blood_group: '' as Schemas['BloodGroup'] | '',
		rhesus: 'positive' as Schemas['Rhesus'],
		collected_on: today(),
		expires_on: ''
	});
	let bags = $state([blank()]);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/blood/components', {
				params: { path: { facility_id } }
			})
			.then(({ data }) => (components = data?.items.filter((c) => c.is_active) ?? []));
	});

	/** Another bag of the same delivery, usually of the same component. */
	function another() {
		const last = bags.at(-1);
		bags.push(last ? { ...last, key: next++, number: '' } : blank());
	}

	/** The last day a component keeps, as a proposal. */
	function propose(bag: (typeof bags)[number]) {
		const c = components.find((x) => x.id === bag.component_id);
		if (!c || !bag.collected_on) return;
		const passed = Math.round((Date.parse(today()) - Date.parse(bag.collected_on)) / 86_400_000);
		bag.expires_on = inDays(c.shelf_days - passed);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/blood/bags', {
			params: { path: { facility_id } },
			body: {
				source,
				bags: bags.map((b) => ({
					number: b.number,
					component_id: b.component_id,
					blood_group: b.blood_group as Schemas['BloodGroup'],
					rhesus: b.rhesus,
					collected_on: b.collected_on,
					expires_on: b.expires_on
				}))
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		saved();
		onclose();
	}
</script>

<Dialog open title="Terima darah dari luar" size="lg" error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Asal darah" id="source" hint="Misalnya UDD PMI kota setempat.">
			<Input id="source" required maxlength={200} bind:value={source} />
		</Field>
		{#each bags as bag, i (bag.key)}
			<fieldset class="grid gap-3 rounded-lg border p-3 sm:grid-cols-3">
				<legend class="px-1 text-sm font-semibold">Kantong {i + 1}</legend>
				<Field label="Nomor kantong" id={`number${i}`}>
					<Input id={`number${i}`} required maxlength={60} bind:value={bag.number} />
				</Field>
				<Field label="Komponen" id={`component${i}`}>
					<Select
						id={`component${i}`}
						required
						bind:value={bag.component_id}
						onchange={() => propose(bag)}
					>
						<option value="" disabled>Pilih</option>
						{#each components as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Tanggal pengambilan" id={`collected${i}`}>
					<Input
						id={`collected${i}`}
						type="date"
						required
						max={today()}
						bind:value={bag.collected_on}
						onchange={() => propose(bag)}
					/>
				</Field>
				<GroupFields bind:form={bags[i]!} prefix={`bag${i}_`} />
				<Field label="Kedaluwarsa" id={`expires${i}`}>
					<Input
						id={`expires${i}`}
						type="date"
						required
						min={today()}
						bind:value={bag.expires_on}
					/>
				</Field>
				{#if bags.length > 1}
					<Button size="sm" variant="ghost" onclick={() => bags.splice(i, 1)}>Hapus kantong</Button>
				{/if}
			</fieldset>
		{/each}
		<Button variant="outline" onclick={another}>Tambah kantong</Button>
		<FormActions label="Simpan" loading={busy} oncancel={onclose} />
	</form>
</Dialog>
