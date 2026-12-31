<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Reference ranges of a test by sex and age. The first that fits the
     patient is used. -->
<script lang="ts" module>
	import type { Schemas } from '@rosela/api-client';
	import { given } from '#lib/forms.js';

	export interface TypedRange {
		sex: '' | 'male' | 'female';
		age_unit: Schemas['AgeUnit'];
		from_age: string;
		below_age: string;
		low: string;
		high: string;
		critical_low: string;
		critical_high: string;
		text: string;
	}

	export const fromRange = (r: Schemas['PatientRange']): TypedRange => ({
		sex: r.sex === 'male' || r.sex === 'female' ? r.sex : '',
		age_unit: r.age_unit,
		from_age: r.from_age?.toString() ?? '',
		below_age: r.below_age?.toString() ?? '',
		low: r.low ?? '',
		high: r.high ?? '',
		critical_low: r.critical_low ?? '',
		critical_high: r.critical_high ?? '',
		text: r.text ?? ''
	});

	const age = (typed: string) => (typed.trim() === '' ? undefined : Number(typed));

	/** A range to send; a text result has no numbers. */
	export function toRange(r: TypedRange, type: Schemas['ValueType']): Schemas['PatientRange'] {
		const number = (typed: string) => (type === 'numeric' ? given(typed) : undefined);
		return {
			sex: r.sex || undefined,
			age_unit: r.age_unit,
			from_age: age(r.from_age),
			below_age: age(r.below_age),
			low: number(r.low),
			high: number(r.high),
			critical_low: number(r.critical_low),
			critical_high: number(r.critical_high),
			text: given(r.text)
		};
	}
</script>

<script lang="ts">
	import { Button, Field, Input, Select } from '@rosela/ui';

	let { ranges = $bindable(), numeric }: { ranges: TypedRange[]; numeric: boolean } = $props();

	function add() {
		ranges.push({
			sex: '',
			age_unit: 'year',
			from_age: '',
			below_age: '',
			low: '',
			high: '',
			critical_low: '',
			critical_high: '',
			text: ''
		});
	}
</script>

<div class="grid gap-3">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<div>
			<h3 class="text-sm font-semibold">Rujukan menurut umur dan jenis kelamin</h3>
			<p class="text-xs text-muted-foreground">
				Yang pertama cocok dengan pasien dipakai. Bila tidak ada, rujukan di atas yang dipakai.
			</p>
		</div>
		<Button size="sm" variant="outline" onclick={add}>Tambah rujukan</Button>
	</div>
	{#each ranges as r, n (n)}
		<div class="grid gap-3 rounded-lg border p-3 sm:grid-cols-4">
			<Field label="Jenis kelamin" id="r{n}-sex">
				<Select id="r{n}-sex" bind:value={r.sex}>
					<option value="">Semua</option>
					<option value="male">Laki-laki</option>
					<option value="female">Perempuan</option>
				</Select>
			</Field>
			<Field label="Satuan umur" id="r{n}-unit">
				<Select id="r{n}-unit" bind:value={r.age_unit}>
					<option value="day">Hari</option>
					<option value="month">Bulan</option>
					<option value="year">Tahun</option>
				</Select>
			</Field>
			<Field label="Mulai umur" id="r{n}-from">
				<Input id="r{n}-from" bind:value={r.from_age} inputmode="numeric" />
			</Field>
			<Field label="Sebelum umur" id="r{n}-below">
				<Input id="r{n}-below" bind:value={r.below_age} inputmode="numeric" />
			</Field>
			{#if numeric}
				<Field label="Rujukan bawah" id="r{n}-low">
					<Input id="r{n}-low" bind:value={r.low} inputmode="decimal" />
				</Field>
				<Field label="Rujukan atas" id="r{n}-high">
					<Input id="r{n}-high" bind:value={r.high} inputmode="decimal" />
				</Field>
				<Field label="Kritis bawah" id="r{n}-clow">
					<Input id="r{n}-clow" bind:value={r.critical_low} inputmode="decimal" />
				</Field>
				<Field label="Kritis atas" id="r{n}-chigh">
					<Input id="r{n}-chigh" bind:value={r.critical_high} inputmode="decimal" />
				</Field>
			{/if}
			<div class="flex items-end gap-2 sm:col-span-4">
				<div class="flex-1">
					<Field label="Rujukan teks" id="r{n}-text">
						<Input id="r{n}-text" bind:value={r.text} />
					</Field>
				</div>
				<Button variant="ghost" onclick={() => ranges.splice(n, 1)}>Hapus</Button>
			</div>
		</div>
	{/each}
</div>
