// SPDX-License-Identifier: AGPL-3.0-or-later
// Login for doctors and nurses. Uses the same validation and error text as
// the web app (@rosela/forms, @rosela/i18n).
import { loginForm, mfaCodeForm } from '@rosela/forms';
import { errorText, t } from '@rosela/i18n';
import { router } from 'expo-router';
import { useEffect, useState } from 'react';
import { ActivityIndicator, Pressable, StyleSheet, Text, TextInput, View } from 'react-native';
import { api, loadSession, saveLogin } from '../lib/api';
import { loadMe } from '../lib/session';
import { radius, space, usePalette } from '../lib/theme';

export default function Login() {
	const p = usePalette();
	const [step, setStep] = useState<'password' | 'mfa'>('password');
	const [username, setUsername] = useState('');
	const [password, setPassword] = useState('');
	const [code, setCode] = useState('');
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);

	useEffect(() => {
		loadSession().then(async (tokens) => {
			if (!tokens) return;
			if (!(await loadMe())) router.replace('/home');
		});
	}, []);

	async function submit() {
		setError(null);
		setBusy(true);
		try {
			if (step === 'password') {
				const v = loginForm.safeParse({ username, password });
				if (!v.success) return setError(t(v.error.issues[0]?.message ?? 'common.required'));
				const { data, error: e } = await api.POST('/api/v1/auth/login', { body: v.data });
				if (!data?.access_token) return setError(errorText(e));
				await saveLogin(data);
				setPassword('');
				if (data.status === 'mfa_required') setStep('mfa');
				else {
					await loadMe();
					router.replace('/home');
				}
			} else {
				const v = mfaCodeForm.safeParse({ code });
				if (!v.success) return setError(t('auth.mfa_invalid'));
				const { data, error: e } = await api.POST('/api/v1/auth/mfa/verify', { body: v.data });
				if (!data?.access_token) return setError(errorText(e));
				await saveLogin(data);
				await loadMe();
				router.replace('/home');
			}
		} finally {
			setBusy(false);
		}
	}

	const input = [
		styles.input,
		{ borderColor: p.input, color: p.foreground, backgroundColor: p.card }
	];
	return (
		<View style={[styles.screen, { backgroundColor: p.background }]}>
			<Text style={[styles.title, { color: p.foreground }]}>
				Rosela<Text style={{ color: p.primary }}>-SIMRS</Text>
			</Text>
			{step === 'password' ? (
				<>
					<TextInput
						style={input}
						placeholder="Nama pengguna"
						placeholderTextColor={p.mutedForeground}
						autoCapitalize="none"
						autoComplete="username"
						value={username}
						onChangeText={setUsername}
					/>
					<TextInput
						style={input}
						placeholder="Kata sandi"
						placeholderTextColor={p.mutedForeground}
						secureTextEntry
						autoComplete="current-password"
						value={password}
						onChangeText={setPassword}
					/>
				</>
			) : (
				<TextInput
					style={input}
					placeholder="Kode verifikasi"
					placeholderTextColor={p.mutedForeground}
					keyboardType="number-pad"
					autoComplete="one-time-code"
					value={code}
					onChangeText={setCode}
				/>
			)}
			{error ? <Text style={{ color: p.destructive }}>{error}</Text> : null}
			<Pressable
				accessibilityRole="button"
				style={[styles.button, { backgroundColor: p.primary, opacity: busy ? 0.6 : 1 }]}
				onPress={submit}
				disabled={busy}
			>
				{busy ? (
					<ActivityIndicator color={p.primaryForeground} />
				) : (
					<Text style={[styles.buttonText, { color: p.primaryForeground }]}>
						{t('action.login')}
					</Text>
				)}
			</Pressable>
		</View>
	);
}

const styles = StyleSheet.create({
	screen: { flex: 1, justifyContent: 'center', padding: space[6], gap: space[4] },
	title: { fontSize: 28, fontWeight: '700', marginBottom: space[4] },
	input: {
		borderWidth: 1,
		borderRadius: radius.md,
		paddingHorizontal: space[3],
		height: 48,
		fontSize: 16
	},
	button: { height: 48, borderRadius: radius.md, alignItems: 'center', justifyContent: 'center' },
	buttonText: { fontSize: 16, fontWeight: '600' }
});
