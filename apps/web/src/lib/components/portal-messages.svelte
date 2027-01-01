<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The patient's side of the conversations with the facility. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import PortalThread from '#lib/components/portal-thread.svelte';

	let items = $state<Schemas['Conversation'][]>([]);
	let form = $state({ kind: 'question' as Schemas['ConversationKind'], subject: '', body: '' });
	let replies = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/portal/conversations');
		if (data) items = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void load();
	});

	async function start(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/portal/conversations', { body: form });
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		form = { kind: 'question', subject: '', body: '' };
		await load();
	}

	async function answer(e: SubmitEvent, conversation_id: string) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/portal/conversations/{conversation_id}/messages', {
			params: { path: { conversation_id } },
			body: { body: replies[conversation_id] ?? '' }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		replies[conversation_id] = '';
		await load();
	}
</script>

<FormError message={failure} />

<Card
	title="Tulis pesan"
	description="Jawaban muncul di halaman ini. Untuk keadaan darurat, datang ke IGD atau telepon 119."
>
	<form class="grid gap-3" onsubmit={start}>
		<div class="grid gap-3 sm:grid-cols-[12rem_1fr]">
			<Field label="Jenis" id="kind">
				<Select id="kind" bind:value={form.kind}>
					<option value="question">{t('portal.kind.question')}</option>
					<option value="complaint">{t('portal.kind.complaint')}</option>
					<option value="suggestion">{t('portal.kind.suggestion')}</option>
				</Select>
			</Field>
			<Field label="Perihal" id="subject">
				<Input id="subject" maxlength={150} bind:value={form.subject} />
			</Field>
		</div>
		<Field label="Pesan" id="message">
			<Textarea id="message" rows={4} maxlength={4000} bind:value={form.body} />
		</Field>
		<div>
			<Button type="submit" loading={busy} disabled={!form.subject.trim() || !form.body.trim()}>
				Kirim
			</Button>
		</div>
	</form>
</Card>

{#each items as k (k.id)}
	<Card title={k.subject} description={t(`portal.kind.${k.kind}`)} contentClass="grid gap-3">
		{#if k.closed}<Badge>Selesai</Badge>{/if}
		<PortalThread messages={k.messages} mine="patient" />
		{#if !k.closed}
			<form class="flex flex-wrap items-end gap-2" onsubmit={(e) => answer(e, k.id)}>
				<div class="min-w-48 flex-1">
					<Textarea
						aria-label="Balasan untuk {k.subject}"
						rows={2}
						maxlength={4000}
						bind:value={replies[k.id]}
					/>
				</div>
				<Button type="submit" variant="outline" disabled={busy || !replies[k.id]?.trim()}>
					Balas
				</Button>
			</form>
		{/if}
	</Card>
{:else}
	<p class="text-sm text-muted-foreground">Belum ada pesan.</p>
{/each}
