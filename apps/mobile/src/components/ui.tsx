// SPDX-License-Identifier: AGPL-3.0-or-later
// Small building blocks in the Rosela look: cards, buttons, fields, badges.
import type { ReactNode } from 'react';
import {
	ActivityIndicator,
	Pressable,
	StyleSheet,
	Text,
	TextInput,
	View,
	type TextInputProps
} from 'react-native';
import { radius, space, usePalette } from '../lib/theme';

export function Card({ title, children }: { title?: string; children: ReactNode }) {
	const p = usePalette();
	return (
		<View style={[styles.card, { backgroundColor: p.card, borderColor: p.border }]}>
			{title ? <Text style={[styles.cardTitle, { color: p.foreground }]}>{title}</Text> : null}
			{children}
		</View>
	);
}

export function Button({
	label,
	onPress,
	busy = false,
	variant = 'primary',
	disabled = false
}: {
	label: string;
	onPress: () => void;
	busy?: boolean;
	variant?: 'primary' | 'outline';
	disabled?: boolean;
}) {
	const p = usePalette();
	const primary = variant === 'primary';
	return (
		<Pressable
			accessibilityRole="button"
			accessibilityState={{ disabled: disabled || busy }}
			onPress={onPress}
			disabled={disabled || busy}
			style={[
				styles.button,
				primary
					? { backgroundColor: p.primary }
					: { borderWidth: 1, borderColor: p.input, backgroundColor: p.card },
				{ opacity: disabled || busy ? 0.6 : 1 }
			]}
		>
			{busy ? (
				<ActivityIndicator color={primary ? p.primaryForeground : p.foreground} />
			) : (
				<Text style={[styles.buttonText, { color: primary ? p.primaryForeground : p.foreground }]}>
					{label}
				</Text>
			)}
		</Pressable>
	);
}

export function Field({
	label,
	hint,
	...input
}: { label: string; hint?: string } & TextInputProps) {
	const p = usePalette();
	return (
		<View style={{ gap: space[1] }}>
			<Text style={{ color: p.foreground, fontWeight: '600' }}>{label}</Text>
			<TextInput
				placeholderTextColor={p.mutedForeground}
				{...input}
				style={[
					styles.input,
					input.multiline ? styles.multiline : null,
					{ borderColor: p.input, color: p.foreground, backgroundColor: p.card }
				]}
			/>
			{hint ? <Text style={{ color: p.mutedForeground, fontSize: 13 }}>{hint}</Text> : null}
		</View>
	);
}

export function Badge({
	text,
	tone = 'neutral'
}: {
	text: string;
	tone?: 'neutral' | 'primary' | 'warning' | 'danger' | 'success';
}) {
	const p = usePalette();
	const color = {
		neutral: p.mutedForeground,
		primary: p.primary,
		warning: p.warning,
		danger: p.destructive,
		success: p.success
	}[tone];
	return (
		<View style={[styles.badge, { borderColor: color }]}>
			<Text style={{ color, fontSize: 12, fontWeight: '600' }}>{text}</Text>
		</View>
	);
}

export function Muted({ children }: { children: ReactNode }) {
	const p = usePalette();
	return <Text style={{ color: p.mutedForeground }}>{children}</Text>;
}

export function ErrorText({ message }: { message: string | null }) {
	const p = usePalette();
	return message ? (
		<Text accessibilityRole="alert" style={{ color: p.destructive }}>
			{message}
		</Text>
	) : null;
}

const styles = StyleSheet.create({
	card: { borderWidth: 1, borderRadius: radius.lg, padding: space[4], gap: space[2] },
	cardTitle: { fontSize: 16, fontWeight: '700' },
	button: {
		minHeight: 48,
		paddingHorizontal: space[4],
		borderRadius: radius.md,
		alignItems: 'center',
		justifyContent: 'center'
	},
	buttonText: { fontSize: 16, fontWeight: '600' },
	input: {
		borderWidth: 1,
		borderRadius: radius.md,
		paddingHorizontal: space[3],
		minHeight: 48,
		fontSize: 16
	},
	multiline: { minHeight: 96, paddingTop: space[3], textAlignVertical: 'top' },
	badge: {
		borderWidth: 1,
		borderRadius: 999,
		paddingHorizontal: space[2],
		paddingVertical: 2,
		alignSelf: 'flex-start'
	}
});
