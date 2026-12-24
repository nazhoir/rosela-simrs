<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Patient identity fields as Permenkes 24/2022 article 14 asks for them:
     NIK (or the reason there is none), name, birth, sex and social data.
     Used to register a new patient and to correct an existing one. -->
<script lang="ts" module>
	export type PatientFormValue = {
		nik: string;
		nik_absent_reason: string;
		other_identifier: string;
		full_name: string;
		birth_place: string;
		birth_date: string;
		sex: string;
		religion: string;
		occupation: string;
		education: string;
		marital_status: string;
		phone: string;
		address: string;
		village: string;
		district: string;
		regency: string;
		province: string;
		mother_name: string;
		emergency_name: string;
		emergency_phone: string;
	};

	export function emptyPatient(): PatientFormValue {
		return {
			nik: '',
			nik_absent_reason: '',
			other_identifier: '',
			full_name: '',
			birth_place: '',
			birth_date: '',
			sex: '',
			religion: '',
			occupation: '',
			education: '',
			marital_status: '',
			phone: '',
			address: '',
			village: '',
			district: '',
			regency: '',
			province: '',
			mother_name: '',
			emergency_name: '',
			emergency_phone: ''
		};
	}

	/** Form values from a patient record (nulls become empty strings). */
	export function fromPatient(p: Record<string, unknown>): PatientFormValue {
		const v = emptyPatient();
		for (const key of Object.keys(v) as (keyof PatientFormValue)[]) {
			const x = p[key];
			v[key] = typeof x === 'string' ? x : '';
		}
		return v;
	}
</script>

<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Field, Input, Select } from '@rosela/ui';

	let {
		value = $bindable(),
		errors = {}
	}: { value: PatientFormValue; errors?: Record<string, string> } = $props();

	const religions = ['islam', 'protestant', 'catholic', 'hindu', 'buddhist', 'confucian', 'other'];
	const educations = [
		'none',
		'primary',
		'junior_high',
		'senior_high',
		'diploma',
		'bachelor',
		'master',
		'doctorate'
	];
	const maritals = ['single', 'married', 'divorced', 'widowed'];
	const reasons = ['newborn', 'foreign_national', 'unidentified', 'not_recorded'];
	const sexes = ['male', 'female', 'unknown'];
</script>

<section class="grid gap-4 rounded-xl border bg-card p-5">
	<h2 class="text-lg font-bold">Identitas pasien</h2>
	<div class="grid gap-x-4 gap-y-3.5 sm:grid-cols-2 lg:grid-cols-3">
		<Field label="NIK" id="nik" error={errors.nik} hint="16 angka sesuai KTP atau KK">
			<Input
				id="nik"
				bind:value={value.nik}
				inputmode="numeric"
				autocomplete="off"
				class="tabular-nums"
				invalid={!!errors.nik}
			/>
		</Field>
		<Field label="Tanpa NIK karena" id="nik_absent_reason" error={errors.nik_absent_reason}>
			<Select id="nik_absent_reason" bind:value={value.nik_absent_reason}>
				<option value="">Pasien punya NIK</option>
				{#each reasons as r (r)}<option value={r}>{t(`nik_reason.${r}`)}</option>{/each}
			</Select>
		</Field>
		{#if value.nik_absent_reason === 'foreign_national'}
			<Field label="Nomor paspor" id="other_identifier" error={errors.other_identifier}>
				<Input
					id="other_identifier"
					bind:value={value.other_identifier}
					invalid={!!errors.other_identifier}
				/>
			</Field>
		{/if}
		<Field label="Nama lengkap" id="full_name" error={errors.full_name}>
			<Input id="full_name" bind:value={value.full_name} invalid={!!errors.full_name} />
		</Field>
		<Field label="Tempat lahir" id="birth_place" error={errors.birth_place}>
			<Input id="birth_place" bind:value={value.birth_place} />
		</Field>
		<Field label="Tanggal lahir" id="birth_date" error={errors.birth_date}>
			<Input
				id="birth_date"
				type="date"
				bind:value={value.birth_date}
				invalid={!!errors.birth_date}
			/>
		</Field>
		<fieldset class="grid gap-1.5">
			<legend class="pb-1.5 text-sm font-medium">Jenis kelamin</legend>
			<div class="flex min-h-11 flex-wrap items-center gap-x-5 gap-y-2">
				{#each sexes as s (s)}
					<label class="flex items-center gap-2 text-sm">
						<input
							type="radio"
							name="sex"
							value={s}
							bind:group={value.sex}
							class="size-4.5 accent-primary"
						/>
						{t(`sex.${s}`)}
					</label>
				{/each}
			</div>
			{#if errors.sex}<p class="text-sm text-destructive">{errors.sex}</p>{/if}
		</fieldset>
		<Field label="Nomor HP (WhatsApp)" id="phone" error={errors.phone}>
			<Input
				id="phone"
				type="tel"
				bind:value={value.phone}
				inputmode="tel"
				invalid={!!errors.phone}
			/>
		</Field>
	</div>
</section>

<section class="grid gap-4 rounded-xl border bg-card p-5">
	<h2 class="text-lg font-bold">Data sosial dan alamat</h2>
	<div class="grid gap-x-4 gap-y-3.5 sm:grid-cols-2 lg:grid-cols-3">
		<Field label="Agama" id="religion">
			<Select id="religion" bind:value={value.religion}>
				<option value="">Pilih</option>
				{#each religions as r (r)}<option value={r}>{t(`religion.${r}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Pendidikan" id="education">
			<Select id="education" bind:value={value.education}>
				<option value="">Pilih</option>
				{#each educations as r (r)}<option value={r}>{t(`education.${r}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Status perkawinan" id="marital_status">
			<Select id="marital_status" bind:value={value.marital_status}>
				<option value="">Pilih</option>
				{#each maritals as r (r)}<option value={r}>{t(`marital.${r}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Pekerjaan" id="occupation" error={errors.occupation}>
			<Input id="occupation" bind:value={value.occupation} />
		</Field>
		<Field label="Nama ibu kandung" id="mother_name" error={errors.mother_name}>
			<Input id="mother_name" bind:value={value.mother_name} />
		</Field>
		<div class="sm:col-span-2 lg:col-span-3">
			<Field label="Alamat" id="address" error={errors.address}>
				<Input id="address" bind:value={value.address} autocomplete="street-address" />
			</Field>
		</div>
		<Field label="Kelurahan/desa" id="village">
			<Input id="village" bind:value={value.village} />
		</Field>
		<Field label="Kecamatan" id="district">
			<Input id="district" bind:value={value.district} />
		</Field>
		<Field label="Kabupaten/kota" id="regency">
			<Input id="regency" bind:value={value.regency} />
		</Field>
		<Field label="Provinsi" id="province">
			<Input id="province" bind:value={value.province} />
		</Field>
		<Field label="Kontak darurat" id="emergency_name">
			<Input id="emergency_name" bind:value={value.emergency_name} />
		</Field>
		<Field label="HP kontak darurat" id="emergency_phone" error={errors.emergency_phone}>
			<Input
				id="emergency_phone"
				type="tel"
				bind:value={value.emergency_phone}
				invalid={!!errors.emergency_phone}
			/>
		</Field>
	</div>
</section>
