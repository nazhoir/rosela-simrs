<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The chart of accounts and the posting rules that use it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { session } from '#lib/session.svelte.js';
	import { ruleLabel } from './rules.js';

	let {
		accounts,
		rules,
		onadd,
		onchange,
		onrules
	}: {
		accounts: Schemas['Account'][];
		rules: Schemas['PostingRule'][];
		onadd: () => void;
		onchange: (
			account: Schemas['Account'],
			change: { is_active?: boolean; is_cash?: boolean }
		) => void;
		onrules: () => void;
	} = $props();

	const canManage = session.can('finance.account.manage');
	const accountName = (id: string | null | undefined) => {
		const a = accounts.find((x) => x.id === id);
		return a ? `${a.code} ${a.name}` : null;
	};
</script>

<div class="flex flex-wrap items-start gap-4">
	<Card title="Bagan akun" class="min-w-0 flex-[1_1_380px]">
		{#snippet actions()}
			{#if canManage}
				<Button size="sm" onclick={onadd}>Tambah akun</Button>
			{/if}
		{/snippet}
		<ul class="grid gap-1 text-sm">
			{#each accounts as a (a.id)}
				<li class="flex items-center justify-between gap-2">
					<span class={a.is_active ? '' : 'text-muted-foreground line-through'}>
						<span class="font-mono text-xs">{a.code}</span>
						{a.name}
						<span class="text-xs text-muted-foreground">
							· {a.is_cash ? 'Kas dan bank' : t(`account.kind.${a.kind}`)}
						</span>
					</span>
					{#if canManage}
						<span class="flex shrink-0">
							{#if a.kind === 'asset'}
								<Button
									size="sm"
									variant="ghost"
									onclick={() => onchange(a, { is_cash: !a.is_cash })}
								>
									{a.is_cash ? 'Bukan kas' : 'Jadikan kas'}
								</Button>
							{/if}
							<Button
								size="sm"
								variant="ghost"
								onclick={() => onchange(a, { is_active: !a.is_active })}
							>
								{a.is_active ? 'Nonaktifkan' : 'Aktifkan'}
							</Button>
						</span>
					{/if}
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada akun.</li>
			{/each}
		</ul>
	</Card>
	<Card
		title="Aturan posting"
		description="Akun yang dipakai saat tagihan lunas: akun aset untuk tiap cara bayar, akun pendapatan untuk tiap jenis rincian."
		class="min-w-0 flex-[1_1_380px]"
	>
		{#snippet actions()}
			{#if canManage && rules.length > 0}
				<Button size="sm" variant="outline" onclick={onrules}>Ubah aturan</Button>
			{/if}
		{/snippet}
		<ul class="grid gap-1 text-sm">
			{#each rules as r (r.key)}
				<li class="flex flex-wrap justify-between gap-x-4 border-b py-1 last:border-0">
					<span class="text-muted-foreground">{ruleLabel(r.key)}</span>
					<span class={r.account_id ? '' : 'text-destructive'}>
						{accountName(r.account_id) ?? 'Belum diisi'}
					</span>
				</li>
			{/each}
		</ul>
	</Card>
</div>
