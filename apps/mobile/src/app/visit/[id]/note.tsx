// SPDX-License-Identifier: AGPL-3.0-or-later
// Writing CPPT in SOAP form. The draft is saved on the server (never on the
// phone) and can be finished on the web; a signed note cannot change, and
// a correction is made on the web within 2 x 24 hours.
import { errorText } from '@rosela/i18n';
import { router, useLocalSearchParams } from 'expo-router';
import { useEffect, useState } from 'react';
import { Alert, KeyboardAvoidingView, Platform, ScrollView } from 'react-native';
import { Button, ErrorText, Field, Muted } from '../../../components/ui';
import { api } from '../../../lib/api';
import { useSession } from '../../../lib/session';
import { space, usePalette } from '../../../lib/theme';

type Soap = { subjective: string; objective: string; assessment: string; plan: string };
const empty: Soap = { subjective: '', objective: '', assessment: '', plan: '' };

export default function NoteEditor() {
	const p = usePalette();
	const { id } = useLocalSearchParams<{ id: string }>();
	const { facilityId } = useSession();
	const [soap, setSoap] = useState<Soap>(empty);
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState<'save' | 'sign' | null>(null);
	const [saved, setSaved] = useState(false);

	useEffect(() => {
		if (!facilityId || !id) return;
		api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/record', {
				params: { path: { facility_id: facilityId, visit_id: id } }
			})
			.then(({ data }) => {
				const d = data?.notes.find((n) => n.is_mine && n.status === 'draft');
				if (d)
					setSoap({
						subjective: d.subjective ?? '',
						objective: d.objective ?? '',
						assessment: d.assessment ?? '',
						plan: d.plan ?? ''
					});
			});
	}, [facilityId, id]);

	const set = (k: keyof Soap) => (v: string) => {
		setSaved(false);
		setSoap((s) => ({ ...s, [k]: v }));
	};

	async function save(): Promise<boolean> {
		if (!facilityId || !id) return false;
		setError(null);
		const body = Object.fromEntries(
			Object.entries(soap).map(([k, v]) => [k, v.trim() ? v.trim() : null])
		);
		const { error: e } = await api.PUT('/api/v1/facilities/{facility_id}/visits/{visit_id}/note', {
			params: { path: { facility_id: facilityId, visit_id: id } },
			body
		});
		if (e) {
			setError(errorText(e));
			return false;
		}
		setSaved(true);
		return true;
	}

	async function saveDraft() {
		setBusy('save');
		await save();
		setBusy(null);
	}

	function sign() {
		Alert.alert(
			'Tanda tangani CPPT?',
			'Catatan yang sudah ditandatangani tidak bisa diubah. Koreksi dibuat sebagai catatan baru.',
			[
				{ text: 'Batal', style: 'cancel' },
				{
					text: 'Tanda tangani',
					onPress: async () => {
						if (!facilityId || !id) return;
						setBusy('sign');
						if (await save()) {
							const { error: e } = await api.POST(
								'/api/v1/facilities/{facility_id}/visits/{visit_id}/note/sign',
								{
									params: { path: { facility_id: facilityId, visit_id: id } },
									body: { finish: false }
								}
							);
							if (e) setError(errorText(e));
							else router.back();
						}
						setBusy(null);
					}
				}
			]
		);
	}

	const filled = Object.values(soap).some((v) => v.trim());
	return (
		<KeyboardAvoidingView
			style={{ flex: 1, backgroundColor: p.background }}
			behavior={Platform.OS === 'ios' ? 'padding' : undefined}
		>
			<ScrollView
				contentContainerStyle={{ padding: space[4], gap: space[3] }}
				keyboardShouldPersistTaps="handled"
			>
				<Field
					label="S (Subjective)"
					multiline
					value={soap.subjective}
					onChangeText={set('subjective')}
				/>
				<Field
					label="O (Objective)"
					multiline
					value={soap.objective}
					onChangeText={set('objective')}
				/>
				<Field
					label="A (Assessment)"
					multiline
					value={soap.assessment}
					onChangeText={set('assessment')}
				/>
				<Field label="P (Plan)" multiline value={soap.plan} onChangeText={set('plan')} />
				<ErrorText message={error} />
				{saved ? <Muted>Draf tersimpan.</Muted> : null}
				<Button
					variant="outline"
					label="Simpan draf"
					onPress={saveDraft}
					busy={busy === 'save'}
					disabled={!filled || busy !== null}
				/>
				<Button
					label="Tanda tangani"
					onPress={sign}
					busy={busy === 'sign'}
					disabled={!filled || busy !== null}
				/>
			</ScrollView>
		</KeyboardAvoidingView>
	);
}
