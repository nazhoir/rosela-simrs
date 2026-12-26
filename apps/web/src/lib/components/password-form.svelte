<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Changes the signed-in user's password. With `required`, it replaces the
     page until a temporary password from an admin is changed. -->
<script lang="ts">
	import { passwordChangeForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '../api.js';
	import { validate } from '../forms.js';
	import { session } from '../session.svelte.js';
	import FormActions from './form-actions.svelte';
	import FormError from './form-error.svelte';

	let { required = false }: { required?: boolean } = $props();
	let form = $state({ current_password: '', new_password: '', new_password_confirm: '' });
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let done = $state(false);
	let busy = $state(false);
	let open = $state(false);

	function start() {
		form = { current_password: '', new_password: '', new_password_confirm: '' };
		errors = {};
		failure = null;
		done = false;
		open = true;
	}

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		done = false;
		const v = validate(passwordChangeForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { error } = await api.POST('/api/v1/auth/password', {
			body: { current_password: v.data.current_password, new_password: v.data.new_password }
		});
		busy = false;
		if (error) {
			const field = (error as { error?: { params?: { field?: string } } }).error?.params?.field;
			if (field && field in form) errors = { [field]: errorText(error, { bare: true }) };
			else failure = errorText(error);
			return;
		}
		form = { current_password: '', new_password: '', new_password_confirm: '' };
		done = true;
		open = false;
		// Permissions come back once the temporary password is gone.
		if (required) await session.load();
	}
</script>

{#snippet fields()}
	<Field label={t('password.current')} id="current_password" error={errors.current_password}>
		<Input
			id="current_password"
			type="password"
			autocomplete="current-password"
			bind:value={form.current_password}
			invalid={!!errors.current_password}
		/>
	</Field>
	<Field label={t('password.new')} id="new_password" error={errors.new_password}>
		<Input
			id="new_password"
			type="password"
			autocomplete="new-password"
			bind:value={form.new_password}
			invalid={!!errors.new_password}
		/>
	</Field>
	<Field
		label={t('password.confirm')}
		id="new_password_confirm"
		error={errors.new_password_confirm}
	>
		<Input
			id="new_password_confirm"
			type="password"
			autocomplete="new-password"
			bind:value={form.new_password_confirm}
			invalid={!!errors.new_password_confirm}
		/>
	</Field>
{/snippet}

{#if required}
	<Card
		class="max-w-xl"
		title={t('password.required_title')}
		description={t('password.required_help')}
	>
		<form class="grid gap-4" onsubmit={submit} novalidate>
			<FormError message={failure} />
			{@render fields()}
			<div><Button type="submit" loading={busy}>{t('action.save')}</Button></div>
		</form>
	</Card>
{:else}
	<Card title={t('password.title')} description={t('password.help')}>
		{#if done}
			<p class="mb-3 text-sm text-success" role="status">{t('password.changed')}</p>
		{/if}
		<Button variant="outline" onclick={start}>{t('password.title')}</Button>
	</Card>
	<Dialog bind:open title={t('password.title')} error={failure}>
		<form class="grid gap-4" onsubmit={submit} novalidate>
			{@render fields()}
			<FormActions loading={busy} oncancel={() => (open = false)} />
		</form>
	</Dialog>
{/if}
