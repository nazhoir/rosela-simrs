// SPDX-License-Identifier: AGPL-3.0-or-later
// The round list: the doctor's own open visits, or a unit's for a nurse.
// Pull down to refresh. Nothing is kept on the device.
import type { Schemas } from '@rosela/api-client';
import { errorText, t } from '@rosela/i18n';
import { router, useFocusEffect } from 'expo-router';
import { useCallback, useEffect, useState } from 'react';
import { FlatList, Pressable, RefreshControl, ScrollView, Text, View } from 'react-native';
import { Badge, Button, Card, ErrorText, Muted } from '../components/ui';
import { api, saveTokens } from '../lib/api';
import { cpptLine, vitalsLine } from '../lib/format';
import { chooseFacility, clearSession, loadMe, useSession } from '../lib/session';
import { space, usePalette } from '../lib/theme';

type Unit = Schemas['Unit'];

export default function Home() {
	const p = usePalette();
	const { me, facilityId, facility } = useSession();
	const [units, setUnits] = useState<Unit[]>([]);
	const [unitId, setUnitId] = useState<string | null>(null);
	const [rounds, setRounds] = useState<Schemas['Rounds'] | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [loading, setLoading] = useState(false);

	useEffect(() => {
		if (!me) loadMe().then((r) => r && setError(errorText(r.error)));
	}, [me]);

	useEffect(() => {
		if (!facilityId) return;
		setUnitId(null);
		api
			.GET('/api/v1/facilities/{facility_id}/units', {
				params: { path: { facility_id: facilityId } }
			})
			.then(({ data }) =>
				setUnits(
					(data?.items ?? []).filter(
						(u) => u.is_active && (u.kind === 'outpatient' || u.kind === 'emergency')
					)
				)
			);
	}, [facilityId]);

	const load = useCallback(async () => {
		if (!facilityId) return;
		setLoading(true);
		setError(null);
		const { data, error: e } = await api.GET('/api/v1/facilities/{facility_id}/rounds', {
			params: { path: { facility_id: facilityId }, query: { unit_id: unitId ?? undefined } }
		});
		setLoading(false);
		if (data) setRounds(data);
		else setError(errorText(e));
	}, [facilityId, unitId]);

	useFocusEffect(
		useCallback(() => {
			void load();
		}, [load])
	);

	async function logout() {
		await api.POST('/api/v1/auth/logout');
		await saveTokens(null);
		clearSession();
		router.replace('/');
	}

	const header = (
		<View style={{ gap: space[3], paddingBottom: space[3] }}>
			{me ? (
				<Text style={{ color: p.foreground, fontSize: 20, fontWeight: '700' }}>
					{rounds?.practitioner_name ?? me.display_name}
				</Text>
			) : null}
			{rounds?.practitioner_kind ? (
				<Muted>{t(`practitioner.${rounds.practitioner_kind}`)}</Muted>
			) : null}
			{me?.must_change_password ? (
				<Text style={{ color: p.warning }}>{t('password.change_on_web')}</Text>
			) : null}
			{me && me.facilities.length > 1 ? (
				<ScrollView horizontal contentContainerStyle={{ gap: space[2] }}>
					{me.facilities.map((f) => (
						<Chip
							key={f.facility.id}
							label={f.facility.name}
							on={f.facility.id === facilityId}
							onPress={() => chooseFacility(f.facility.id)}
						/>
					))}
				</ScrollView>
			) : facility ? (
				<Muted>{facility.facility.name}</Muted>
			) : null}
			<ScrollView horizontal contentContainerStyle={{ gap: space[2] }}>
				<Chip label="Pasien saya" on={unitId === null} onPress={() => setUnitId(null)} />
				{units.map((u) => (
					<Chip key={u.id} label={u.name} on={unitId === u.id} onPress={() => setUnitId(u.id)} />
				))}
			</ScrollView>
			<ErrorText message={error} />
			{rounds && unitId === null && !rounds.practitioner_name ? (
				<Card>
					<Muted>
						Akun Anda belum tertaut ke data pegawai di fasilitas ini, jadi daftar pasien Anda
						kosong. Minta admin menautkannya di menu Pengguna, atau pilih unit di atas.
					</Muted>
				</Card>
			) : null}
		</View>
	);

	return (
		<FlatList
			style={{ backgroundColor: p.background }}
			contentContainerStyle={{ padding: space[4], gap: space[3] }}
			data={rounds?.patients ?? []}
			keyExtractor={(x) => x.visit.id}
			ListHeaderComponent={header}
			ListEmptyComponent={
				rounds && (unitId !== null || rounds.practitioner_name) ? (
					<Muted>Tidak ada pasien yang masih dilayani.</Muted>
				) : undefined
			}
			ListFooterComponent={
				<View style={{ paddingTop: space[6] }}>
					<Button variant="outline" label={t('action.logout')} onPress={logout} />
				</View>
			}
			refreshControl={<RefreshControl refreshing={loading} onRefresh={load} />}
			renderItem={({ item }) => <PatientRow item={item} />}
		/>
	);
}

function PatientRow({ item }: { item: Schemas['RoundPatient'] }) {
	const p = usePalette();
	const v = item.visit;
	const vitals = vitalsLine(item.vitals);
	return (
		<Pressable
			accessibilityRole="button"
			onPress={() => router.push({ pathname: '/visit/[id]', params: { id: v.id } })}
		>
			<Card>
				<View style={{ flexDirection: 'row', justifyContent: 'space-between', gap: space[2] }}>
					<Text style={{ color: p.foreground, fontWeight: '700', flex: 1 }}>{v.patient_name}</Text>
					<Text style={{ color: p.primary, fontWeight: '700' }}>{v.queue_code}</Text>
				</View>
				<Muted>
					{v.mrn} · {t(`sex.short.${v.sex}`)}
					{v.age_years != null ? ` · ${v.age_years} th` : ''} · {v.unit_name}
				</Muted>
				<View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: space[2] }}>
					<Badge text={t(`visit.status.${v.status}`)} tone="primary" />
					<Badge text={cpptLine(item)} tone={item.my_draft ? 'warning' : 'neutral'} />
				</View>
				{vitals ? <Text style={{ color: p.foreground }}>{vitals}</Text> : null}
			</Card>
		</Pressable>
	);
}

function Chip({ label, on, onPress }: { label: string; on: boolean; onPress: () => void }) {
	const p = usePalette();
	return (
		<Pressable
			accessibilityRole="button"
			accessibilityState={{ selected: on }}
			onPress={onPress}
			style={{
				borderWidth: 1,
				borderColor: on ? p.primary : p.input,
				backgroundColor: on ? p.secondary : p.card,
				borderRadius: 999,
				paddingHorizontal: space[3],
				paddingVertical: space[2]
			}}
		>
			<Text style={{ color: on ? p.secondaryForeground : p.foreground }}>{label}</Text>
		</Pressable>
	);
}
