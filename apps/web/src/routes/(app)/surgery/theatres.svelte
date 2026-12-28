<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The operating theatres of the facility. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let { theatres, onchange }: { theatres: Schemas['Theatre'][]; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let open = $state(false);
	let theatre = $state({ code: '', name: '' });
	let theatreEdit = $state<string | null>(null);

	function startTheatre(x?: Schemas['Theatre']) {
		theatreEdit = x?.id ?? null;
		theatre = { code: x?.code ?? '', name: x?.name ?? '' };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveTheatre(e: SubmitEvent) {
		e.preventDefault();
		const existing = theatres.find((x) => x.id === theatreEdit);
		const body = { ...theatre, is_active: existing?.is_active ?? true };
		const { error } = theatreEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}', {
					params: { path: { facility_id, theatre_id: theatreEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/surgery/theatres', {
					params: { path: { facility_id } },
					body
				});
		if (error) failure = errorText(error);
		else {
			close();
			onchange();
		}
	}

	async function toggleTheatre(x: Schemas['Theatre']) {
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}',
			{
				params: { path: { facility_id, theatre_id: x.id } },
				body: { code: x.code, name: x.name, is_active: !x.is_active }
			}
		);
		if (error) failure = errorText(error);
		else {
			failure = null;
			onchange();
		}
	}
</script>

<FormError message={open ? null : failure} />
<div><Button onclick={() => startTheatre()}>Tambah kamar operasi</Button></div>
<Card>
	<ul class="grid gap-2">
		{#each theatres as x (x.id)}
			<li class="flex flex-wrap items-center justify-between gap-2 text-sm">
				<span><span class="font-mono text-xs">{x.code}</span> · {x.name}</span>
				<span class="flex items-center gap-2">
					<ActiveBadge active={x.is_active} />
					<Button size="sm" variant="ghost" onclick={() => startTheatre(x)}>Ubah</Button>
					<Button size="sm" variant="ghost" onclick={() => toggleTheatre(x)}>
						{x.is_active ? 'Nonaktifkan' : 'Aktifkan'}
					</Button>
				</span>
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Belum ada kamar operasi.</li>
		{/each}
	</ul>
</Card>

<Dialog
	{open}
	title={theatreEdit ? 'Ubah kamar operasi' : 'Tambah kamar operasi'}
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveTheatre} novalidate>
		<Field label="Kode" id="t-code">
			<Input id="t-code" bind:value={theatre.code} disabled={!!theatreEdit} />
		</Field>
		<Field label="Nama" id="t-name"><Input id="t-name" bind:value={theatre.name} /></Field>
		<FormActions label={theatreEdit ? t('action.save') : t('action.add')} oncancel={close} />
	</form>
</Dialog>
