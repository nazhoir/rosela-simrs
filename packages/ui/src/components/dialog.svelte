<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A shadcn-svelte dialog for forms. The content exists only while it is
     open, so every opening starts clean. Clicking outside does nothing,
     because a slip of the mouse must not throw away what was typed; Escape
     and the close button close it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import { cn } from '../utils';
	import Alert from './alert.svelte';
	import * as Dialog from './ui/dialog/index.js';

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

	const widths = { sm: 'sm:max-w-md', md: 'sm:max-w-2xl', lg: 'sm:max-w-4xl', xl: 'sm:max-w-6xl' };
	let content = $state<HTMLElement | null>(null);

	/** Starts in the first field of the form rather than on a button. */
	function focusFirstField(e: Event) {
		const field = content?.querySelector<HTMLElement>(
			'[data-dialog-body] :is(input, select, textarea):not(:disabled, [type="hidden"])'
		);
		if (!field) return;
		e.preventDefault();
		field.focus();
	}
</script>

<Dialog.Root
	bind:open
	onOpenChange={(next) => {
		if (!next) onclose?.();
	}}
>
	<Dialog.Content
		bind:ref={content}
		interactOutsideBehavior="ignore"
		onOpenAutoFocus={focusFirstField}
		class={cn(
			'flex max-h-[calc(100dvh-2rem)] w-[calc(100vw-2rem)] max-w-[calc(100vw-2rem)] flex-col gap-0 overflow-hidden p-0 print:hidden',
			widths[size]
		)}
	>
		<Dialog.Header class="border-b px-5 py-4 pe-12">
			<Dialog.Title class="font-heading text-lg font-bold">{title}</Dialog.Title>
			{#if description}<Dialog.Description>{description}</Dialog.Description>{/if}
		</Dialog.Header>
		<div class="grid min-h-0 gap-4 overflow-y-auto px-5 py-4" data-dialog-body>
			{#if error}<Alert tone="danger">{error}</Alert>{/if}
			{@render children()}
		</div>
	</Dialog.Content>
</Dialog.Root>
