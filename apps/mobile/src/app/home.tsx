// SPDX-License-Identifier: AGPL-3.0-or-later
// After login: the active facility. Ward rounds, CPPT and schedules arrive
// in phase 2 (see the architecture document).
import type { Schemas } from '@rosela/api-client';
import { errorText, t } from '@rosela/i18n';
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { api, saveTokens } from '../lib/api';
import { radius, space, usePalette } from '../lib/theme';

export default function Home() {
	const p = usePalette();
	const [me, setMe] = useState<Schemas['Me'] | null>(null);
	const [error, setError] = useState<string | null>(null);

	useEffect(() => {
		api
			.GET('/api/v1/auth/me')
			.then(({ data, error: e }) => (data ? setMe(data) : setError(errorText(e))));
	}, []);

	async function logout() {
		await api.POST('/api/v1/auth/logout');
		await saveTokens(null);
		router.replace('/');
	}

	return (
		<View style={[styles.screen, { backgroundColor: p.background }]}>
			{error ? <Text style={{ color: p.destructive }}>{error}</Text> : null}
			{me ? (
				<>
					<Text style={[styles.title, { color: p.foreground }]}>Halo, {me.display_name}</Text>
					{me.must_change_password ? (
						<Text style={{ color: p.warning }}>{t('password.change_on_web')}</Text>
					) : null}
					{me.facilities.map((f) => (
						<View
							key={f.facility.id}
							style={[styles.card, { backgroundColor: p.card, borderColor: p.border }]}
						>
							<Text style={{ color: p.foreground, fontWeight: '600' }}>{f.facility.name}</Text>
							<Text style={{ color: p.mutedForeground }}>
								{t(`facility.kind.${f.facility.kind}`)}
							</Text>
						</View>
					))}
					<Text style={{ color: p.mutedForeground }}>
						Daftar pasien, visite dan CPPT hadir di fase 2.
					</Text>
				</>
			) : null}
			<Pressable
				accessibilityRole="button"
				onPress={logout}
				style={[styles.button, { borderColor: p.input }]}
			>
				<Text style={{ color: p.foreground }}>{t('action.logout')}</Text>
			</Pressable>
		</View>
	);
}

const styles = StyleSheet.create({
	screen: { flex: 1, padding: space[6], gap: space[4] },
	title: { fontSize: 22, fontWeight: '700' },
	card: { borderWidth: 1, borderRadius: radius.lg, padding: space[4], gap: space[1] },
	button: {
		height: 44,
		borderWidth: 1,
		borderRadius: radius.md,
		alignItems: 'center',
		justifyContent: 'center'
	}
});
