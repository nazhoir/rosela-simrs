<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Step-by-step guides for admins, doctors and staff. Each step says what
     to do and opens the page where it is done; ticks are kept on this
     computer for the signed-in user. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { Badge, Button, Card, Checkbox, Item, Progress, Tabs } from '@rosela/ui';
	import { desktop } from '#lib/desktop.js';
	import { device } from '#lib/device.js';
	import { GuideProgress, guideFor, guides, type GuideId } from '#lib/guides.svelte.js';
	import { session } from '#lib/session.svelte.js';

	const mine = guideFor((perm) => session.can(perm));
	let current = $state<GuideId>(mine);
	const progress = new GuideProgress(session.me?.user_id ?? 'anonymous');

	/** Whether this user can open the page of a step here. */
	function allowed(perm?: string): boolean {
		if (!perm) return true;
		if (perm === 'device:desktop') return device.isDesktop();
		if (perm === 'device:local') return desktop.isLocal;
		return session.can(perm);
	}

	const stepIds = Object.fromEntries(
		guides.map((g) => [g.id, g.sections.flatMap((s) => s.steps.map((step) => step.id))])
	) as Record<GuideId, string[]>;
	const doneCount = $derived(
		Object.fromEntries(
			guides.map((g) => [g.id, stepIds[g.id].filter((id) => progress.done[id]).length])
		) as Record<GuideId, number>
	);
</script>

<div class="grid gap-1">
	<h1 class="text-2xl font-extrabold">Panduan</h1>
	<p class="max-w-3xl text-muted-foreground">
		Langkah demi langkah untuk admin, dokter dan petugas. Setiap langkah membuka halaman tempat
		langkah itu dikerjakan. Centang langkah yang sudah selesai; tanda centang disimpan di komputer
		ini.
	</p>
</div>

<Tabs.Root bind:value={() => current, (v) => (current = v as GuideId)}>
	<Tabs.List aria-label="Pilih panduan" class="flex-wrap group-data-horizontal/tabs:h-auto">
		{#each guides as g (g.id)}
			<Tabs.Trigger value={g.id} class="gap-2 px-3">
				{g.label}
				{#if g.id === mine}<Badge tone="primary">Untuk Anda</Badge>{/if}
			</Tabs.Trigger>
		{/each}
	</Tabs.List>

	{#each guides as g (g.id)}
		<Tabs.Content value={g.id} class="mt-4 grid gap-4">
			<Card>
				<div class="grid gap-3">
					<div class="grid gap-1">
						<h2 class="text-lg font-bold">{g.title}</h2>
						<p class="text-sm text-muted-foreground">{g.summary}</p>
					</div>
					<div class="flex flex-wrap items-center gap-3">
						<Progress
							value={doneCount[g.id]}
							max={stepIds[g.id].length}
							class="h-2 max-w-sm flex-1"
							aria-label="Kemajuan {g.label}"
						/>
						<span class="text-sm text-muted-foreground tabular-nums">
							{doneCount[g.id]} dari {stepIds[g.id].length} langkah selesai
						</span>
						{#if doneCount[g.id] > 0}
							<Button size="sm" variant="ghost" onclick={() => progress.reset(stepIds[g.id])}>
								Ulangi dari awal
							</Button>
						{/if}
					</div>
				</div>
			</Card>

			{#each g.sections as section (section.title)}
				<Card title={section.title}>
					<ol class="grid gap-2">
						{#each section.steps as step, n (step.id)}
							<li>
								<Item.Root variant="outline" class={progress.done[step.id] ? 'bg-muted/50' : ''}>
									<Item.Media class="self-start pt-0.5">
										<Checkbox
											id="step-{step.id}"
											checked={!!progress.done[step.id]}
											onCheckedChange={(checked) => progress.set(step.id, checked)}
											aria-label="Tandai selesai: {step.title}"
										/>
									</Item.Media>
									<Item.Content>
										<Item.Title>
											<label for="step-{step.id}" class="cursor-pointer">
												{n + 1}. {step.title}
											</label>
										</Item.Title>
										<Item.Description class="line-clamp-none">{step.body}</Item.Description>
									</Item.Content>
									{#if step.route}
										<Item.Actions>
											{#if allowed(step.perm)}
												<Button size="sm" variant="outline" href={resolve(step.route as '/(app)')}>
													{step.action}
												</Button>
											{:else}
												<span class="text-xs text-muted-foreground">
													Butuh hak akses yang belum Anda miliki
												</span>
											{/if}
										</Item.Actions>
									{/if}
								</Item.Root>
							</li>
						{/each}
					</ol>
				</Card>
			{/each}
		</Tabs.Content>
	{/each}
</Tabs.Root>
