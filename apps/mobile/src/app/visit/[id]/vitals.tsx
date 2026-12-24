// SPDX-License-Identifier: AGPL-3.0-or-later
// Recording vital signs at the bedside. The server checks each value
// against plausible ranges, as on the web.
import { errorText } from '@rosela/i18n';
import { router, useLocalSearchParams } from 'expo-router';
import { useState } from 'react';
import { KeyboardAvoidingView, Platform, ScrollView, View } from 'react-native';
import { Button, ErrorText, Field } from '../../../components/ui';
import { api } from '../../../lib/api';
import { parseNumber } from '../../../lib/format';
import { useSession } from '../../../lib/session';
import { space, usePalette } from '../../../lib/theme';

const fields = [
	['systolic', 'Sistolik (mmHg)', 'int'],
	['diastolic', 'Diastolik (mmHg)', 'int'],
	['pulse', 'Nadi (x/menit)', 'int'],
	['respiratory_rate', 'Napas (x/menit)', 'int'],
	['temperature', 'Suhu (°C)', 'decimal'],
	['oxygen_saturation', 'SpO2 (%)', 'int'],
	['weight', 'Berat badan (kg)', 'decimal'],
	['height', 'Tinggi badan (cm)', 'decimal'],
	['pain_score', 'Skala nyeri (0 sampai 10)', 'int']
] as const;

type Key = (typeof fields)[number][0];

export default function VitalsForm() {
	const p = usePalette();
	const { id } = useLocalSearchParams<{ id: string }>();
	const { facilityId } = useSession();
	const [values, setValues] = useState<Record<Key, string>>(
		Object.fromEntries(fields.map(([k]) => [k, ''])) as Record<Key, string>
	);
	const [note, setNote] = useState('');
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);

	async function save() {
		if (!facilityId || !id) return;
		setError(null);
		const body: Record<string, number | string | null> = { note: note.trim() || null };
		for (const [k, label, kind] of fields) {
			const n = parseNumber(values[k]);
			if (n === 'invalid' || (kind === 'int' && n !== null && !Number.isInteger(n))) {
				setError(`${label}: isi dengan angka.`);
				return;
			}
			body[k] = n === null ? null : kind === 'decimal' ? n.toFixed(1) : n;
		}
		if (fields.every(([k]) => body[k] === null)) {
			setError('Isi setidaknya satu tanda vital.');
			return;
		}
		setBusy(true);
		const { error: e } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals',
			{ params: { path: { facility_id: facilityId, visit_id: id } }, body }
		);
		setBusy(false);
		if (e) setError(errorText(e));
		else router.back();
	}

	return (
		<KeyboardAvoidingView
			style={{ flex: 1, backgroundColor: p.background }}
			behavior={Platform.OS === 'ios' ? 'padding' : undefined}
		>
			<ScrollView
				contentContainerStyle={{ padding: space[4], gap: space[3] }}
				keyboardShouldPersistTaps="handled"
			>
				<View style={{ gap: space[3] }}>
					{fields.map(([k, label, kind]) => (
						<Field
							key={k}
							label={label}
							keyboardType={kind === 'int' ? 'number-pad' : 'decimal-pad'}
							value={values[k]}
							onChangeText={(v) => setValues((s) => ({ ...s, [k]: v }))}
						/>
					))}
					<Field label="Catatan" multiline value={note} onChangeText={setNote} />
				</View>
				<ErrorText message={error} />
				<Button label="Simpan" onPress={save} busy={busy} />
			</ScrollView>
		</KeyboardAvoidingView>
	);
}
