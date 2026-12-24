// SPDX-License-Identifier: AGPL-3.0-or-later
// One patient at the bedside or in the clinic: allergies first, the latest
// vital signs, diagnoses and the CPPT notes of the visit. Opening it is
// logged on the server like on the web.
import type { Schemas } from '@rosela/api-client';
import { errorText, t } from '@rosela/i18n';
import { router, useFocusEffect, useLocalSearchParams } from 'expo-router';
import { useCallback, useState } from 'react';
import { RefreshControl, ScrollView, Text, View } from 'react-native';
import { Badge, Button, Card, ErrorText, Muted } from '../../../components/ui';
import { api } from '../../../lib/api';
import { dayClock, vitalsLine } from '../../../lib/format';
import { useSession } from '../../../lib/session';
import { space, usePalette } from '../../../lib/theme';

export default function VisitRecord() {
	const p = usePalette();
	const { id } = useLocalSearchParams<{ id: string }>();
	const { facilityId, can } = useSession();
	const [record, setRecord] = useState<Schemas['ClinicalRecord'] | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [loading, setLoading] = useState(false);

	const load = useCallback(async () => {
		if (!facilityId || !id) return;
		setLoading(true);
		const { data, error: e } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/record',
			{ params: { path: { facility_id: facilityId, visit_id: id } } }
		);
		setLoading(false);
		if (data) {
			setRecord(data);
			setError(null);
		} else setError(errorText(e));
	}, [facilityId, id]);

	useFocusEffect(
		useCallback(() => {
			void load();
		}, [load])
	);

	const r = record;
	const notes = (r?.notes ?? []).filter((n) => n.status === 'signed' && !n.replaced_by);
	const draft = r?.notes.find((n) => n.is_mine && n.status === 'draft');
	const current = r?.vitals[0];
	const diagnoses = (r?.diagnoses ?? []).filter((d) => !d.removed_at);

	return (
		<ScrollView
			style={{ backgroundColor: p.background }}
			contentContainerStyle={{ padding: space[4], gap: space[3] }}
			refreshControl={<RefreshControl refreshing={loading} onRefresh={load} />}
		>
			<ErrorText message={error} />
			{r ? (
				<>
					<View style={{ gap: space[1] }}>
						<Text style={{ color: p.foreground, fontSize: 20, fontWeight: '700' }}>
							{r.patient.full_name}
						</Text>
						<Muted>
							{r.patient.mrn} · {t(`sex.${r.patient.sex}`)}
							{r.visit.age_years != null ? ` · ${r.visit.age_years} tahun` : ''}
						</Muted>
						<Muted>
							{r.visit.unit_name} · {r.visit.queue_code} · {t(`visit.status.${r.visit.status}`)}
						</Muted>
					</View>

					<Card title="Alergi">
						{r.allergies.length === 0 ? (
							<Muted>Tidak ada alergi tercatat.</Muted>
						) : (
							r.allergies.map((a) => (
								<View key={a.id} style={{ flexDirection: 'row', gap: space[2], flexWrap: 'wrap' }}>
									<Badge text={a.substance} tone={a.severity === 'severe' ? 'danger' : 'warning'} />
									{a.reaction ? <Muted>{a.reaction}</Muted> : null}
								</View>
							))
						)}
					</Card>

					<Card title="Tanda vital">
						{current ? (
							<>
								<Text style={{ color: p.foreground }}>{vitalsLine(current)}</Text>
								<Muted>
									{current.recorded_by_name}, {dayClock(current.recorded_at)}
									{current.pain_score != null ? ` · nyeri ${current.pain_score}/10` : ''}
								</Muted>
							</>
						) : (
							<Muted>Belum dicatat.</Muted>
						)}
						{r.editable && can('emr.vital.record') ? (
							<Button
								variant="outline"
								label="Catat tanda vital"
								onPress={() =>
									router.push({ pathname: '/visit/[id]/vitals', params: { id: r.visit.id } })
								}
							/>
						) : null}
					</Card>

					{diagnoses.length > 0 ? (
						<Card title="Diagnosis">
							{diagnoses.map((d) => (
								<Text key={d.id} style={{ color: p.foreground }}>
									{d.code} {d.display}
									{d.kind === 'primary' ? ' (utama)' : ''}
								</Text>
							))}
						</Card>
					) : null}

					<Card title="CPPT">
						{notes.length === 0 ? <Muted>Belum ada catatan yang ditandatangani.</Muted> : null}
						{notes.map((n) => (
							<View key={n.id} style={{ gap: space[1], paddingVertical: space[1] }}>
								<Text style={{ color: p.foreground, fontWeight: '600' }}>
									{n.author_name}
									{n.author_profession ? ` · ${t(`practitioner.${n.author_profession}`)}` : ''}
								</Text>
								<Muted>{n.signed_at ? dayClock(n.signed_at) : ''}</Muted>
								<Soap label="S" text={n.subjective} />
								<Soap label="O" text={n.objective} />
								<Soap label="A" text={n.assessment} />
								<Soap label="P" text={n.plan} />
							</View>
						))}
						{r.editable && can('emr.note.write') ? (
							<Button
								label={draft ? 'Lanjutkan draf CPPT' : 'Tulis CPPT'}
								onPress={() =>
									router.push({ pathname: '/visit/[id]/note', params: { id: r.visit.id } })
								}
							/>
						) : null}
						{!r.editable ? <Muted>Rekam medis kunjungan ini sudah ditutup.</Muted> : null}
					</Card>
				</>
			) : null}
		</ScrollView>
	);
}

function Soap({ label, text }: { label: string; text?: string | null }) {
	const p = usePalette();
	if (!text) return null;
	return (
		<Text style={{ color: p.foreground }}>
			<Text style={{ fontWeight: '700' }}>{label}: </Text>
			{text}
		</Text>
	);
}
