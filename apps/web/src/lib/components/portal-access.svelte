<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A patient's access to the patient portal: invite (the activation code
     is shown once, to hand over in person), invite again after a forgotten
     password, or revoke. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card } from '@rosela/ui';
	import { api, serverOrigin } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let { patientId }: { patientId: string } = $props();
	const facility_id = session.facilityId!;
	let access = $state<Schemas['PortalAccess'] | null>(null);
	let invite = $state<Schemas['PortalInvite'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	// The full address, so the patient can type it on their own device.
	const portalUrl = `${serverOrigin()}/portal`;

	async function load() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/portal', {
			params: { path: { facility_id, patient_id: patientId } }
		});
		if (res.data) access = res.data;
		else failure = errorText(res.error);
	}
	$effect(() => {
		void patientId;
		invite = null;
		void load();
	});

	async function sendInvite() {
		busy = true;
		const res = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/invite',
			{ params: { path: { facility_id, patient_id: patientId } } }
		);
		busy = false;
		if (res.data) {
			invite = res.data;
			failure = null;
			await load();
		} else failure = errorText(res.error);
	}

	async function revoke() {
		busy = true;
		const res = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/portal/revoke',
			{ params: { path: { facility_id, patient_id: patientId } } }
		);
		busy = false;
		if (res.data) {
			access = res.data;
			invite = null;
			failure = null;
		} else failure = errorText(res.error);
	}
</script>

<Card title="Portal pasien">
	<div class="grid gap-3 text-sm">
		<FormError message={failure} />
		{#if access}
			<p>
				{#if access.status}
					<Badge
						tone={access.status === 'active'
							? 'success'
							: access.status === 'revoked'
								? 'danger'
								: 'primary'}
					>
						{t(`portal.status.${access.status}`)}
					</Badge>
					{access.last_login_at ? `· terakhir masuk ${formatDateTime(access.last_login_at)}` : ''}
				{:else}
					Pasien belum diundang ke portal.
				{/if}
			</p>
		{/if}
		{#if invite}
			<div class="rounded-md bg-muted p-3">
				<p>Berikan kode ini kepada pasien secara langsung. Kode hanya tampil sekali.</p>
				<p class="font-mono text-2xl tracking-widest">{invite.code}</p>
				<p class="text-xs text-muted-foreground">
					No. RM {invite.mrn} · berlaku sampai {formatDateTime(invite.expires_at)} · aktifkan di halaman
					{portalUrl}
				</p>
			</div>
		{/if}
		<div class="flex flex-wrap gap-2">
			<Button variant="outline" loading={busy} onclick={sendInvite}>
				{access?.status ? 'Undang ulang (lupa kata sandi)' : 'Undang ke portal'}
			</Button>
			{#if access?.status && access.status !== 'revoked'}
				<Button variant="outline" disabled={busy} onclick={revoke}>Cabut akses</Button>
			{/if}
		</div>
	</div>
</Card>
