<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A modal dialog for forms. The content exists only while it is open, so
     every opening starts clean. Clicking the backdrop does nothing, because a
     slip of the mouse must not throw away what was typed. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { cn } from '../utils';
	import Alert from './alert.svelte';

	let {
		open = $bindable(false),
		title,
		description,
		error,
		size = 'md',
		onclose,
		children
	}: {
		open?: boolean;
		title: string;
		description?: string;
		/** Shown at the top: messages on the page are behind the dialog. */
		error?: string | null;
		size?: 'sm' | 'md' | 'lg' | 'xl';
		onclose?: () => void;
		children: Snippet;
	} = $props();

	const id = $props.id();
	const widths = { sm: 'max-w-md', md: 'max-w-2xl', lg: 'max-w-4xl', xl: 'max-w-6xl' };

	function close() {
		if (!open) return;
		open = false;
		onclose?.();
	}

	function show(node: HTMLDialogElement) {
		const before = document.activeElement;
		node.showModal();
		node
			.querySelector<HTMLElement>(
				'[data-dialog-body] :is(input, select, textarea):not(:disabled, [type="hidden"])'
			)
			?.focus();
		return () => {
			node.close();
			if (before instanceof HTMLElement && before.isConnected) before.focus();
		};
	}
</script>

{#if open}
	<dialog
		{@attach show}
		aria-labelledby="{id}-title"
		aria-describedby={description ? `${id}-description` : undefined}
		oncancel={(e) => {
			// A cancelled file picker inside the form bubbles the same event.
			if (e.target !== e.currentTarget) return;
			e.preventDefault();
			close();
		}}
		onclose={(e) => {
			if (e.target === e.currentTarget && e.currentTarget.isConnected) close();
		}}
		class={cn(
			'm-auto flex max-h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] flex-col overflow-hidden rounded-xl border bg-card p-0 text-card-foreground shadow-lg backdrop:bg-black/50 print:hidden',
			widths[size]
		)}
	>
		<header class="flex items-start justify-between gap-3 border-b px-5 py-4">
			<div class="grid min-w-0 gap-1">
				<h2 class="text-lg font-bold" id="{id}-title">{title}</h2>
				{#if description}
					<p class="text-sm text-muted-foreground" id="{id}-description">{description}</p>
				{/if}
			</div>
			<button
				type="button"
				class="-my-1.5 -me-2 grid size-11 shrink-0 place-items-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
				aria-label="Tutup"
				onclick={close}
			>
				<svg
					width="20"
					height="20"
					viewBox="0 0 24 24"
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					stroke-linecap="round"
					aria-hidden="true"
				>
					<path d="M6 6l12 12M18 6L6 18" />
				</svg>
			</button>
		</header>
		<div class="grid min-h-0 gap-4 overflow-y-auto px-5 py-4" data-dialog-body>
			{#if error}<Alert tone="danger">{error}</Alert>{/if}
			{@render children()}
		</div>
	</dialog>
{/if}
