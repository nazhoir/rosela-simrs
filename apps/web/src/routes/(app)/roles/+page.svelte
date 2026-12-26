<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Roles of the active facility: system roles to look at, and the
     facility's own roles to make, change and delete. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { roleForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const canManage = session.can('iam.role.manage');
	let roles = $state<Schemas['Role'][]>([]);
	let permissions = $state<Schemas['Permission'][]>([]);
	let failure = $state<string | null>(null);
	let note = $state<string | null>(null);
	/** `new` for a new role, a role ID while changing one, null otherwise. */
	let editing = $state<string | null>(null);
	let form = $state({ name: '', permissions: [] as string[] });
	let errors = $state<Record<string, string>>({});
	let busy = $state(false);

	/** Permissions are grouped by module (the first part of the code). */
	const modules = $derived.by(() => {
		const groups: Record<string, Schemas['Permission'][]> = {};
		for (const p of permissions) (groups[p.code.split('.')[0] ?? ''] ??= []).push(p);
		return Object.entries(groups);
	});

	async function load() {
		const [r, p] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/roles', { params: { path: { facility_id } } }),
			api.GET('/api/v1/permissions')
		]);
		if (r.data) roles = r.data.items;
		else failure = errorText(r.error);
		permissions = p.data?.items ?? [];
	}
	onMount(load);

	function start(role?: Schemas['Role']) {
		errors = {};
		failure = null;
		note = null;
		editing = role?.id ?? 'new';
		form = { name: role?.name ?? '', permissions: [...(role?.permissions ?? [])] };
	}

	function toggle(code: string, on: boolean) {
		form.permissions = on
			? [...new Set([...form.permissions, code])]
			: form.permissions.filter((c) => c !== code);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(roleForm, form);
		errors = v.errors ?? {};
		if (!v.data || !editing) return;
		busy = true;
		const res =
			editing === 'new'
				? await api.POST('/api/v1/facilities/{facility_id}/roles', {
						params: { path: { facility_id } },
						body: v.data
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/roles/{role_id}', {
						params: { path: { facility_id, role_id: editing } },
						body: v.data
					});
		busy = false;
		if (!res.data) {
			failure = errorText(res.error);
			return;
		}
		note = editing === 'new' ? t('roles.created', { name: res.data.name }) : t('roles.saved');
		editing = null;
		await load();
	}

	async function remove(role: Schemas['Role']) {
		if (!confirm(t('roles.confirm_delete', { name: role.name }))) return;
		failure = null;
		const { error } = await api.DELETE('/api/v1/facilities/{facility_id}/roles/{role_id}', {
			params: { path: { facility_id, role_id: role.id } }
		});
		if (error) failure = errorText(error);
		else note = t('roles.deleted');
		await load();
	}
</script>

<div class="flex flex-wrap items-start justify-between gap-4">
	<div class="grid gap-1">
		<h1 class="text-2xl font-extrabold">{t('roles.title')}</h1>
		<p class="max-w-2xl text-muted-foreground">{t('roles.help')}</p>
	</div>
	{#if canManage}
		<Button onclick={() => start()}>{t('roles.add')}</Button>
	{/if}
</div>

<FormError message={editing ? null : failure} />
{#if note}<p class="text-sm text-success" role="status">{note}</p>{/if}

<Dialog
	size="lg"
	title={editing === 'new' ? t('roles.add') : t('roles.edit')}
	description={t('roles.not_yours')}
	open={!!editing}
	onclose={() => {
		editing = null;
		failure = null;
	}}
	error={failure}
>
	<form class="grid gap-5" onsubmit={save} novalidate>
		<div class="max-w-md">
			<Field label={t('roles.name')} id="name" error={errors.name}>
				<Input id="name" bind:value={form.name} invalid={!!errors.name} />
			</Field>
		</div>
		<fieldset class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			<legend class="mb-2 text-sm font-medium">{t('roles.permissions')}</legend>
			{#each modules as [module, items] (module)}
				<div class="grid content-start gap-2">
					{#each items as p (p.code)}
						<label class="flex items-start gap-2 text-sm">
							<Checkbox
								class="mt-0.5"
								checked={form.permissions.includes(p.code)}
								disabled={!session.can(p.code)}
								onchange={(e) => toggle(p.code, e.currentTarget.checked)}
							/>
							<span>
								{t(`permission.${p.code}`)}
								<span class="block font-mono text-xs text-muted-foreground">{p.code}</span>
							</span>
						</label>
					{/each}
				</div>
			{/each}
		</fieldset>
		{#if errors.permissions}<p class="text-sm text-destructive">{errors.permissions}</p>{/if}
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>

<div class="grid gap-4 md:grid-cols-2">
	{#each roles as role (role.id)}
		<Card>
			<div class="grid gap-3">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<h2 class="text-base">{role.name}</h2>
					<div class="flex gap-1">
						<Badge tone={role.is_system ? 'neutral' : 'primary'}>
							{role.is_system ? t('roles.system') : t('roles.custom')}
						</Badge>
						<Badge>{t('roles.users', { count: role.user_count })}</Badge>
					</div>
				</div>
				<ul class="grid gap-1 text-sm text-muted-foreground">
					{#each role.permissions as code (code)}
						<li>{t(`permission.${code}`)}</li>
					{/each}
				</ul>
				{#if canManage && !role.is_system}
					<div class="flex gap-2">
						<Button variant="outline" size="sm" onclick={() => start(role)}>
							{t('roles.edit')}
						</Button>
						<Button variant="ghost" size="sm" onclick={() => remove(role)}>
							{t('roles.delete')}
						</Button>
					</div>
				{/if}
			</div>
		</Card>
	{/each}
</div>
