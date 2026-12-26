<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- User accounts of the active facility: add, change roles, link to an
     employee record, reset the password, deactivate. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { userForm, userUpdateForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const canManage = session.can('iam.user.manage');
	let users = $state<Schemas['FacilityUser'][]>([]);
	let roles = $state<Schemas['Role'][]>([]);
	let employees = $state<Schemas['Employee'][]>([]);
	let failure = $state<string | null>(null);
	let note = $state<string | null>(null);

	let adding = $state(false);
	let form = $state({
		username: '',
		display_name: '',
		temporary_password: '',
		role_ids: [] as string[],
		employee_id: ''
	});
	let errors = $state<Record<string, string>>({});
	let busy = $state(false);

	/** The user being changed, with the form values. */
	let editing = $state<{
		user: Schemas['FacilityUser'];
		display_name: string;
		role_ids: string[];
		employee_id: string;
		temporary_password: string;
	} | null>(null);
	let editErrors = $state<Record<string, string>>({});

	const roleName = (id: string) => roles.find((r) => r.id === id)?.name ?? '';
	const employeeName = (id: string | null | undefined) =>
		employees.find((e) => e.id === id)?.full_name ?? '';
	/** Active employees not yet linked to another account. */
	const linkable = (own: string | null | undefined) =>
		employees.filter(
			(e) => e.id === own || (e.is_active && !users.some((u) => u.employee_id === e.id))
		);

	async function load() {
		const path = { params: { path: { facility_id } } };
		const [u, r, e] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/users', path),
			api.GET('/api/v1/facilities/{facility_id}/roles', path),
			session.can('core.employee.read')
				? api.GET('/api/v1/facilities/{facility_id}/employees', path)
				: Promise.resolve({ data: null })
		]);
		if (u.data) users = u.data.items;
		else failure = errorText(u.error);
		roles = r.data?.items ?? [];
		employees = e.data?.items ?? [];
	}
	onMount(load);

	function toggle(list: string[], id: string, on: boolean): string[] {
		return on ? [...new Set([...list, id])] : list.filter((x) => x !== id);
	}

	function fieldError(error: unknown): Record<string, string> | null {
		const field = (error as { error?: { params?: { field?: string } } }).error?.params?.field;
		return field ? { [field]: errorText(error, { bare: true }) } : null;
	}

	function start() {
		failure = null;
		note = null;
		errors = {};
		form = {
			username: '',
			display_name: '',
			temporary_password: '',
			role_ids: [],
			employee_id: ''
		};
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		note = null;
		const v = validate(userForm, { ...form, employee_id: form.employee_id || null });
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/users', {
			params: { path: { facility_id } },
			body: v.data
		});
		busy = false;
		if (!data) {
			const f = fieldError(error);
			if (f) errors = f;
			else failure = errorText(error);
			return;
		}
		note = t('users.created', { name: data.display_name });
		adding = false;
		await load();
	}

	function edit(user: Schemas['FacilityUser']) {
		editErrors = {};
		failure = null;
		note = null;
		editing = {
			user,
			display_name: user.display_name,
			role_ids: [...user.role_ids],
			employee_id: user.employee_id ?? '',
			temporary_password: ''
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		failure = null;
		const v = validate(userUpdateForm, {
			...editing,
			employee_id: editing.employee_id || null
		});
		editErrors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const res = await api.PUT('/api/v1/facilities/{facility_id}/users/{user_id}', {
			params: { path: { facility_id, user_id: editing.user.id } },
			body: v.data
		});
		busy = false;
		if (res.error) {
			const f = fieldError(res.error);
			if (f) editErrors = f;
			else failure = errorText(res.error);
			return;
		}
		note = res.response.status === 204 ? t('users.removed') : t('users.saved');
		editing = null;
		await load();
	}

	async function resetPassword() {
		if (!editing) return;
		failure = null;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/users/{user_id}/reset-password',
			{
				params: { path: { facility_id, user_id: editing.user.id } },
				body: { temporary_password: editing.temporary_password }
			}
		);
		busy = false;
		if (error) {
			editErrors = fieldError(error) ?? {};
			if (!editErrors.temporary_password) failure = errorText(error);
			return;
		}
		note = t('users.password_was_reset');
		editing = null;
		await load();
	}

	async function setActive(user: Schemas['FacilityUser'], active: boolean) {
		if (!active && !confirm(t('users.confirm_deactivate', { name: user.display_name }))) return;
		failure = null;
		const path = { params: { path: { facility_id, user_id: user.id } } };
		const { error } = active
			? await api.POST('/api/v1/facilities/{facility_id}/users/{user_id}/activate', path)
			: await api.POST('/api/v1/facilities/{facility_id}/users/{user_id}/deactivate', path);
		if (error) failure = errorText(error);
		editing = null;
		await load();
	}

	function lastLogin(at: string | null | undefined) {
		return at
			? new Date(at).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' })
			: t('users.never');
	}
</script>

<div class="flex flex-wrap items-start justify-between gap-4">
	<div class="grid gap-1">
		<h1 class="text-2xl font-extrabold">{t('users.title')}</h1>
		<p class="max-w-2xl text-muted-foreground">{t('users.help')}</p>
	</div>
	{#if canManage}
		<Button onclick={start}>{t('users.add')}</Button>
	{/if}
</div>

<FormError message={adding || editing ? null : failure} />
{#if note}<p class="text-sm text-success" role="status">{note}</p>{/if}

<Dialog bind:open={adding} title={t('users.add')} error={failure} onclose={() => (failure = null)}>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<div class="grid gap-4 md:grid-cols-2">
			<Field label={t('users.username')} id="username" error={errors.username}>
				<Input
					id="username"
					autocomplete="off"
					bind:value={form.username}
					invalid={!!errors.username}
				/>
			</Field>
			<Field label={t('users.display_name')} id="display_name" error={errors.display_name}>
				<Input id="display_name" bind:value={form.display_name} invalid={!!errors.display_name} />
			</Field>
			<Field
				label={t('users.temporary_password')}
				id="temporary_password"
				hint={t('users.temporary_password_help')}
				error={errors.temporary_password}
			>
				<Input
					id="temporary_password"
					type="password"
					autocomplete="new-password"
					bind:value={form.temporary_password}
					invalid={!!errors.temporary_password}
				/>
			</Field>
			<Field
				label={t('users.employee')}
				id="employee"
				hint={t('users.employee_help')}
				error={errors.employee_id}
			>
				<Select id="employee" bind:value={form.employee_id}>
					<option value="">{t('users.no_employee')}</option>
					{#each linkable(null) as e (e.id)}
						<option value={e.id}>{e.full_name} · {e.employee_number}</option>
					{/each}
				</Select>
			</Field>
			<fieldset class="grid gap-2">
				<legend class="mb-1.5 text-sm font-medium">{t('users.roles')}</legend>
				{#each roles as role (role.id)}
					<label class="flex items-center gap-2 text-sm">
						<Checkbox
							checked={form.role_ids.includes(role.id)}
							onchange={(e) =>
								(form.role_ids = toggle(form.role_ids, role.id, e.currentTarget.checked))}
						/>
						{role.name}
					</label>
				{/each}
				{#if errors.role_ids}<p class="text-sm text-destructive">{errors.role_ids}</p>{/if}
			</fieldset>
		</div>
		<FormActions loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<Dialog
	size="lg"
	title={editing?.user.display_name ?? ''}
	description={`@${editing?.user.username ?? ''}`}
	open={!!editing}
	onclose={() => {
		editing = null;
		failure = null;
	}}
	error={failure}
>
	{#if editing}
		<div class="grid gap-6 md:grid-cols-2">
			<form class="grid content-start gap-4" onsubmit={save} novalidate>
				<Field label={t('users.display_name')} id="edit_name" error={editErrors.display_name}>
					<Input id="edit_name" bind:value={editing.display_name} />
				</Field>
				<Field
					label={t('users.employee')}
					id="edit_employee"
					hint={t('users.employee_help')}
					error={editErrors.employee_id}
				>
					<Select id="edit_employee" bind:value={editing.employee_id}>
						<option value="">{t('users.no_employee')}</option>
						{#each linkable(editing.user.employee_id) as e (e.id)}
							<option value={e.id}>{e.full_name} · {e.employee_number}</option>
						{/each}
					</Select>
				</Field>
				<fieldset class="grid gap-2">
					<legend class="mb-1.5 text-sm font-medium">{t('users.roles')}</legend>
					{#each roles as role (role.id)}
						<label class="flex items-center gap-2 text-sm">
							<Checkbox
								checked={editing.role_ids.includes(role.id)}
								disabled={editing.user.id === session.me?.user_id}
								onchange={(e) => {
									if (editing)
										editing.role_ids = toggle(editing.role_ids, role.id, e.currentTarget.checked);
								}}
							/>
							{role.name}
						</label>
					{/each}
					<p class="text-sm text-muted-foreground">{t('users.remove_help')}</p>
				</fieldset>
				<FormActions loading={busy} oncancel={() => (editing = null)} />
			</form>
			{#if editing.user.id !== session.me?.user_id}
				<div
					class="grid content-start gap-4 border-t pt-4 md:border-t-0 md:border-l md:ps-6 md:pt-0"
				>
					<Field
						label={t('users.reset_password')}
						id="reset_password"
						hint={t('users.reset_help')}
						error={editErrors.temporary_password}
					>
						<Input
							id="reset_password"
							type="password"
							autocomplete="new-password"
							placeholder={t('users.temporary_password')}
							bind:value={editing.temporary_password}
						/>
					</Field>
					<div>
						<Button
							variant="outline"
							onclick={resetPassword}
							disabled={!editing.temporary_password}
						>
							{t('users.reset_password')}
						</Button>
					</div>
					<div>
						{#if editing.user.is_active}
							<Button
								variant="destructive"
								onclick={() => editing && setActive(editing.user, false)}
							>
								{t('users.deactivate')}
							</Button>
						{:else}
							<Button variant="secondary" onclick={() => editing && setActive(editing.user, true)}>
								{t('users.activate')}
							</Button>
						{/if}
					</div>
				</div>
			{/if}
		</div>
	{/if}
</Dialog>

<Card>
	<DataTable
		columns={[
			t('users.display_name'),
			t('users.roles'),
			t('users.status'),
			t('users.last_login'),
			''
		]}
		rows={users}
		empty={t('users.empty')}
	>
		{#snippet row(u)}
			<td class="px-3 py-2">
				<div class="font-medium">
					{u.display_name}
					{#if u.id === session.me?.user_id}<span class="text-muted-foreground">
							({t('users.you')})
						</span>{/if}
				</div>
				<div class="text-xs text-muted-foreground">
					@{u.username}{#if u.employee_id && employeeName(u.employee_id)}
						· {employeeName(u.employee_id)}{/if}
				</div>
			</td>
			<td class="px-3 py-2">{u.role_ids.map(roleName).join(', ')}</td>
			<td class="px-3 py-2">
				<div class="flex flex-wrap gap-1">
					<Badge tone={u.is_active ? 'success' : 'neutral'}>
						{u.is_active ? t('users.active') : t('users.inactive')}
					</Badge>
					{#if u.must_change_password}<Badge tone="primary">{t('users.must_change')}</Badge>{/if}
					{#if !u.mfa_enabled}<Badge>{t('users.mfa_off')}</Badge>{/if}
				</div>
			</td>
			<td class="px-3 py-2 text-muted-foreground">{lastLogin(u.last_login_at)}</td>
			<td class="px-3 py-2 text-right">
				{#if canManage}
					<Button variant="ghost" size="sm" onclick={() => edit(u)}>{t('users.edit')}</Button>
				{/if}
			</td>
		{/snippet}
	</DataTable>
</Card>
