<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- System admins change the name and the letterhead of the facility. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { facility }: { facility: Schemas['Facility'] } = $props();
	const canChange = $derived(
		session.me?.facilities.some((f) => f.permissions.includes('core.facility.create')) ?? false
	);
	const fields = [
		['name', 'Nama'],
		['address', 'Alamat'],
		['regency', 'Kabupaten atau kota'],
		['province', 'Provinsi'],
		['phone', 'Telepon'],
		['email', 'Email']
	] as const;
	let open = $state(false);
	let draft = $state({ name: '', address: '', regency: '', province: '', phone: '', email: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function start() {
		for (const [key] of fields) draft[key] = facility[key] ?? '';
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/identity', {
			params: { path: { facility_id: facility.id } },
			body: {
				name: draft.name,
				address: given(draft.address),
				regency: given(draft.regency),
				province: given(draft.province),
				phone: given(draft.phone),
				email: given(draft.email)
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!error) {
			open = false;
			await session.load();
		}
	}
</script>

{#if canChange}
	<Button class="mt-4" size="sm" variant="outline" onclick={start}>Ubah kop surat</Button>
	<Dialog
		bind:open
		title="Identitas fasyankes"
		description="Dipakai di kop surat dan dokumen yang dicetak."
		error={failure}
	>
		<form class="grid gap-4" onsubmit={save} novalidate>
			<div class="grid gap-4 sm:grid-cols-2">
				{#each fields as [key, label] (key)}
					<Field {label} id="fi-{key}"><Input id="fi-{key}" bind:value={draft[key]} /></Field>
				{/each}
			</div>
			<FormActions loading={busy} oncancel={() => (open = false)} />
		</form>
	</Dialog>
{/if}
