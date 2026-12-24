// SPDX-License-Identifier: AGPL-3.0-or-later
import { Stack } from 'expo-router';
import { StatusBar } from 'expo-status-bar';
import { usePalette } from '../lib/theme';

export default function RootLayout() {
	const p = usePalette();
	return (
		<>
			<StatusBar style="auto" />
			<Stack
				screenOptions={{
					headerStyle: { backgroundColor: p.card },
					headerTintColor: p.foreground,
					contentStyle: { backgroundColor: p.background }
				}}
			>
				<Stack.Screen name="index" options={{ title: 'Masuk' }} />
				<Stack.Screen name="home" options={{ title: 'Visite' }} />
				<Stack.Screen name="visit/[id]/index" options={{ title: 'Rekam medis' }} />
				<Stack.Screen name="visit/[id]/note" options={{ title: 'CPPT' }} />
				<Stack.Screen name="visit/[id]/vitals" options={{ title: 'Tanda vital' }} />
			</Stack>
		</>
	);
}
