<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What patients write in the portal and its answers, and the
     announcements that the portal shows. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, DataTable, Label, Table, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import PortalThread from '#lib/components/portal-thread.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import AnnouncementDialog from './announcement-dialog.svelte';

	const facility_id = session.facilityId!;
	const can = {
		answer: session.can('portal.message.answer'),
		announce: session.can('portal.announcement.manage')
	};
	let items = $state<Schemas['Conversation'][]>([]);
	let current = $state<Schemas['Conversation'] | null>(null);
	let announcements = $state<Schemas['Announcement'][]>([]);
	let editing = $state<Schemas['Announcement'] | 'new' | null>(null);
	let all = $state(false);
	let reply = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		if (!can.answer) return;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/portal/conversations', {
			params: { path: { facility_id }, query: { all } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	async function loadAnnouncements() {
		if (!can.announce) return;
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/portal/announcements', {
			params: { path: { facility_id } }
		});
		announcements = data?.items ?? [];
	}
	$effect(() => {
		void all;
		void load();
	});
	$effect(() => {
		void loadAnnouncements();
	});

	const of = (conversation_id: string) => ({
		params: { path: { facility_id, conversation_id } }
	});

	async function open(id: string) {
		reply = '';
		failure = null;
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}',
			of(id)
		);
		if (data) {
			current = data;
			await load();
		} else failure = errorText(error);
	}

	async function answer(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}/messages',
			{ ...of(current!.id), body: { body: reply } }
		);
		busy = false;
		if (data) {
			failure = null;
			current = data;
			reply = '';
			await load();
		} else failure = errorText(error);
	}

	async function close() {
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/portal/conversations/{conversation_id}/close',
			of(current!.id)
		);
		busy = false;
		if (data) {
			current = data;
			await load();
		} else failure = errorText(error);
	}

	async function remove(announcement_id: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/portal/announcements/{announcement_id}/remove',
			{ params: { path: { facility_id, announcement_id } } }
		);
		if (error) failure = errorText(error);
		await loadAnnouncements();
	}

	function shows(a: Schemas['Announcement']) {
		if (a.starts_on > today()) return 'Belum tampil';
		return a.ends_on && a.ends_on < today() ? 'Selesai' : 'Tampil';
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.portal_messages')}</h1>
	<p class="text-sm text-muted-foreground">
		Pertanyaan, pengaduan dan saran dari portal pasien, dan pengumuman yang tampil di sana.
	</p>
</div>

<FormError message={failure} />

{#if can.answer}
	<div class="grid items-start gap-4 lg:grid-cols-[2fr_3fr]">
		<Card title="Percakapan" contentClass="grid gap-3">
			<Label class="font-normal"><Checkbox bind:checked={all} /> Termasuk yang sudah selesai</Label>
			<ul class="grid gap-2">
				{#each items as k (k.id)}
					<li>
						<Button
							variant="outline"
							class="h-auto w-full justify-start whitespace-normal p-3 text-left {current?.id ===
							k.id
								? 'border-primary'
								: ''}"
							onclick={() => open(k.id)}
						>
							<span class="grid w-full gap-1 font-normal">
								<span class="flex items-start justify-between gap-2">
									<span class="font-semibold">{k.subject}</span>
									{#if k.closed}
										<Badge>Selesai</Badge>
									{:else if k.waiting}
										<Badge tone="danger">Menunggu jawaban</Badge>
									{:else}
										<Badge tone="success">Dijawab</Badge>
									{/if}
								</span>
								<span class="text-xs text-muted-foreground">
									{t(`portal.kind.${k.kind}`)} · {k.patient_name} · {k.mrn} · {formatDateTime(
										k.last_at
									)}
								</span>
							</span>
						</Button>
					</li>
				{:else}
					<li class="text-sm text-muted-foreground">Belum ada pesan dari pasien.</li>
				{/each}
			</ul>
		</Card>
		{#if current}
			<Card
				title={current.subject}
				description="{current.patient_name} · {current.mrn} · {t(`portal.kind.${current.kind}`)}"
				contentClass="grid gap-4"
			>
				<PortalThread messages={current.messages} mine="staff" />
				{#if current.closed}
					<p class="text-sm text-muted-foreground">Percakapan ini sudah selesai.</p>
				{:else}
					<form class="grid gap-2" onsubmit={answer}>
						<Textarea
							aria-label="Jawaban"
							rows={3}
							maxlength={4000}
							placeholder="Tulis jawaban"
							bind:value={reply}
						/>
						<div class="flex flex-wrap gap-2">
							<Button type="submit" loading={busy} disabled={!reply.trim()}>Kirim jawaban</Button>
							<Button type="button" variant="outline" disabled={busy} onclick={close}>
								Tandai selesai
							</Button>
						</div>
					</form>
				{/if}
			</Card>
		{/if}
	</div>
{/if}

{#if can.announce}
	<Card title="Pengumuman" contentClass="grid gap-3">
		<DataTable
			columns={['Judul', 'Tampil', 'Keadaan', '']}
			rows={announcements}
			empty="Belum ada pengumuman."
		>
			{#snippet row(a)}
				<Table.Cell class="px-3 py-2 whitespace-normal">
					{a.title}
					<span class="block text-xs text-muted-foreground">{a.updated_by_name}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{formatDate(a.starts_on)}{a.ends_on ? ` sampai ${formatDate(a.ends_on)}` : ''}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{shows(a)}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					<Button size="sm" variant="ghost" onclick={() => (editing = a)}>Ubah</Button>
					<Button size="sm" variant="ghost" onclick={() => remove(a.id)}>Hapus</Button>
				</Table.Cell>
			{/snippet}
		</DataTable>
		<div>
			<Button size="sm" variant="outline" onclick={() => (editing = 'new')}>
				Tulis pengumuman
			</Button>
		</div>
	</Card>
{/if}

{#if editing}
	<AnnouncementDialog
		announcement={editing === 'new' ? null : editing}
		onclose={() => (editing = null)}
		onsaved={() => {
			editing = null;
			void loadAnnouncements();
		}}
	/>
{/if}
