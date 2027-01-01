<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Registers a letter, or changes one, with its scan. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { readBase64 } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		letter,
		direction,
		onclose,
		saved
	}: {
		letter: Schemas['Letter'] | null;
		direction: Schemas['LetterDirection'];
		onclose: () => void;
		saved: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	const own = session.facility?.facility.name ?? '';
	const MAX_SIZE = 10 * 1024 * 1024;
	const places = [
		['room', 'Ruang (opsional)'],
		['cabinet', 'Lemari (opsional)'],
		['shelf', 'Rak (opsional)'],
		['folder', 'Map (opsional)']
	] as const;
	// svelte-ignore state_referenced_locally
	const l = letter;
	// svelte-ignore state_referenced_locally
	const incoming = direction === 'incoming';
	let form = $state({
		letter_no: l?.letter_no ?? '',
		letter_on: l?.letter_on ?? today(),
		handled_on: l?.handled_on ?? today(),
		sender: l?.sender ?? (incoming ? '' : own),
		recipient: l?.recipient ?? (incoming ? own : ''),
		subject: l?.subject ?? '',
		classification: l?.classification ?? '',
		secrecy: l?.secrecy ?? ('ordinary' as Schemas['LetterSecrecy']),
		urgency: l?.urgency ?? ('normal' as Schemas['LetterUrgency']),
		attachments: l?.attachments ?? '',
		copies_to: l?.copies_to ?? '',
		reply_by: l?.reply_by ?? '',
		replied_on: l?.replied_on ?? '',
		reply_id: l?.reply_id ?? '',
		room: l?.room ?? '',
		cabinet: l?.cabinet ?? '',
		shelf: l?.shelf ?? '',
		folder: l?.folder ?? '',
		status: l?.status ?? ('new' as Schemas['LetterStatus']),
		note: l?.note ?? ''
	});
	/** The letter once it is saved, so that a failed scan can be sent again. */
	let id = $state(l?.id ?? '');
	let file = $state<File | null>(null);
	let words = $state<Schemas['LetterWords'] | null>(null);
	let answers = $state<Schemas['Letter'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		const path = { facility_id };
		api
			.GET('/api/v1/facilities/{facility_id}/letters/words', { params: { path } })
			.then(({ data }) => (words = data ?? null));
		// Letters the other way that may be the answer.
		api
			.GET('/api/v1/facilities/{facility_id}/letters', {
				params: {
					path,
					query: {
						direction: incoming ? 'outgoing' : 'incoming',
						from: form.letter_on,
						to: today()
					}
				}
			})
			.then(({ data }) => (answers = data?.items ?? []));
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await send();
		busy = false;
		if (failure) return;
		saved();
		onclose();
	}

	async function send(): Promise<string | null> {
		const body = {
			...form,
			direction,
			classification: given(form.classification),
			attachments: given(form.attachments),
			copies_to: given(form.copies_to),
			reply_by: form.reply_by || undefined,
			replied_on: form.replied_on || undefined,
			reply_id: form.reply_id || undefined,
			room: given(form.room),
			cabinet: given(form.cabinet),
			shelf: given(form.shelf),
			folder: given(form.folder),
			note: given(form.note)
		};
		const { data, error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/letters/{letter_id}', {
					params: { path: { facility_id, letter_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/letters', {
					params: { path: { facility_id } },
					body
				});
		if (!data) return errorText(error);
		id = data.id;
		if (!file) return null;
		const scan = await api.PUT('/api/v1/facilities/{facility_id}/letters/{letter_id}/scan', {
			params: { path: { facility_id, letter_id: id } },
			body: { content: await readBase64(file) }
		});
		return scan.error ? errorText(scan.error) : null;
	}
</script>

<Dialog
	open
	title={letter ? `Ubah ${letter.number}` : incoming ? 'Catat surat masuk' : 'Catat surat keluar'}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Nomor surat" id="letter_no">
			<Input id="letter_no" required maxlength={100} bind:value={form.letter_no} />
		</Field>
		<Field label="Tanggal surat" id="letter_on">
			<Input id="letter_on" type="date" required max={today()} bind:value={form.letter_on} />
		</Field>
		<Field label="Pengirim" id="sender">
			<Input id="sender" required maxlength={300} bind:value={form.sender} />
		</Field>
		<Field label="Penerima" id="recipient">
			<Input id="recipient" required maxlength={300} bind:value={form.recipient} />
		</Field>
		<div class="sm:col-span-2">
			<Field label="Perihal" id="subject">
				<Input id="subject" required maxlength={500} bind:value={form.subject} />
			</Field>
		</div>
		<Field label={incoming ? 'Tanggal diterima' : 'Tanggal dikirim'} id="handled_on">
			<Input id="handled_on" type="date" required max={today()} bind:value={form.handled_on} />
		</Field>
		<Field label="Status" id="status">
			<Select id="status" bind:value={form.status}>
				{#each ['new', 'in_progress', 'done'] as const as s (s)}
					<option value={s}>{t(`office.status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Klasifikasi (opsional)" id="classification">
			<Input
				id="classification"
				list="words-classification"
				maxlength={120}
				bind:value={form.classification}
			/>
		</Field>
		<Field label="Sifat" id="secrecy" hint="Surat rahasia hanya terlihat oleh pengelola arsip.">
			<Select id="secrecy" bind:value={form.secrecy}>
				{#each ['ordinary', 'restricted', 'confidential'] as const as s (s)}
					<option value={s}>{t(`office.secrecy.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Kesegeraan" id="urgency">
			<Select id="urgency" bind:value={form.urgency}>
				{#each ['normal', 'soon', 'immediate'] as const as s (s)}
					<option value={s}>{t(`office.urgency.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Lampiran (opsional)" id="attachments">
			<Input id="attachments" maxlength={300} bind:value={form.attachments} />
		</Field>
		<Field label="Tembusan (opsional)" id="copies_to">
			<Input id="copies_to" maxlength={300} bind:value={form.copies_to} />
		</Field>
		<Field label="Batas balas (opsional)" id="reply_by">
			<Input id="reply_by" type="date" bind:value={form.reply_by} />
		</Field>
		<Field label="Dibalas dengan (opsional)" id="reply_id">
			<Select id="reply_id" bind:value={form.reply_id}>
				<option value="">Belum ada di arsip</option>
				{#if l?.reply_id && !answers.some((a) => a.id === l.reply_id)}
					<option value={l.reply_id}>{l.reply_number}</option>
				{/if}
				{#each answers as a (a.id)}<option value={a.id}>{a.number}, {a.subject}</option>{/each}
			</Select>
		</Field>
		<Field label="Tanggal dibalas (opsional)" id="replied_on">
			<Input id="replied_on" type="date" max={today()} bind:value={form.replied_on} />
		</Field>
		{#each places as [key, label] (key)}
			<Field {label} id={key}>
				<Input id={key} list="words-{key}" maxlength={120} bind:value={form[key]} />
			</Field>
		{/each}
		{#each ['classification', 'room', 'cabinet', 'shelf', 'folder'] as const as key (key)}
			<datalist id="words-{key}">
				{#each words?.[key] ?? [] as w (w)}<option value={w}></option>{/each}
			</datalist>
		{/each}
		<Field
			label={letter?.media_type ? 'Ganti pindaian (opsional)' : 'Pindaian (opsional)'}
			id="file"
			hint="PDF, JPEG, PNG atau WebP, paling besar 10 MB."
		>
			<Input
				id="file"
				type="file"
				accept="application/pdf,image/jpeg,image/png,image/webp"
				onchange={(e: Event & { currentTarget: HTMLInputElement }) => {
					file = e.currentTarget.files?.[0] ?? null;
					failure = file && file.size > MAX_SIZE ? t('emr.file_too_large') : null;
				}}
			/>
		</Field>
		<Field label="Catatan (opsional)" id="note">
			<Textarea id="note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<div class="sm:col-span-2">
			<FormActions
				label="Simpan"
				loading={busy}
				disabled={!!file && file.size > MAX_SIZE}
				oncancel={onclose}
			/>
		</div>
	</form>
</Dialog>
