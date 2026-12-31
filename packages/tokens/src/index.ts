// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Design tokens shared by every client. Web, desktop and kiosk read them as
 * CSS variables (generated `theme.css`, used by Tailwind); the Expo app
 * reads the same values from this module.
 *
 * The brand colour comes from the roselle flower (Hibiscus sabdariffa).
 */

export type ColorScheme = 'light' | 'dark';

export interface Palette {
	background: string;
	foreground: string;
	card: string;
	cardForeground: string;
	muted: string;
	mutedForeground: string;
	primary: string;
	primaryForeground: string;
	secondary: string;
	secondaryForeground: string;
	/** Hover and focus surfaces of menus and ghost buttons (shadcn-svelte). */
	accent: string;
	accentForeground: string;
	/** Menus, popovers and tooltips. */
	popover: string;
	popoverForeground: string;
	destructive: string;
	destructiveForeground: string;
	success: string;
	/** Soft green surface for success messages and badges. */
	successSoft: string;
	successSoftForeground: string;
	warning: string;
	border: string;
	input: string;
	ring: string;
	/** The side menu of the web and desktop apps. */
	sidebar: string;
	sidebarForeground: string;
	sidebarPrimary: string;
	sidebarPrimaryForeground: string;
	sidebarAccent: string;
	sidebarAccentForeground: string;
	sidebarBorder: string;
	sidebarRing: string;
}

export const colors: Record<ColorScheme, Palette> = {
	light: {
		background: '#FBF8F7',
		foreground: '#1F1416',
		card: '#FFFFFF',
		cardForeground: '#1F1416',
		muted: '#F3ECEA',
		mutedForeground: '#6E5C5F',
		primary: '#A3123F',
		primaryForeground: '#FFFFFF',
		secondary: '#F6E6EA',
		secondaryForeground: '#5C0A24',
		accent: '#F3ECEA',
		accentForeground: '#1F1416',
		popover: '#FFFFFF',
		popoverForeground: '#1F1416',
		destructive: '#C2261D',
		destructiveForeground: '#FFFFFF',
		success: '#1D7A46',
		successSoft: '#E9F3EE',
		successSoftForeground: '#14532D',
		warning: '#B45309',
		border: '#E7DCD9',
		input: '#DCCFCB',
		ring: '#A3123F',
		sidebar: '#FFFFFF',
		sidebarForeground: '#6E5C5F',
		sidebarPrimary: '#A3123F',
		sidebarPrimaryForeground: '#FFFFFF',
		sidebarAccent: '#F6E6EA',
		sidebarAccentForeground: '#5C0A24',
		sidebarBorder: '#E7DCD9',
		sidebarRing: '#A3123F'
	},
	dark: {
		background: '#141012',
		foreground: '#F5EEEF',
		card: '#1C1719',
		cardForeground: '#F5EEEF',
		muted: '#2A2225',
		mutedForeground: '#B7A6AA',
		primary: '#F0547F',
		primaryForeground: '#1F0710',
		secondary: '#3A1621',
		secondaryForeground: '#F8D6E0',
		accent: '#2A2225',
		accentForeground: '#F5EEEF',
		popover: '#1C1719',
		popoverForeground: '#F5EEEF',
		destructive: '#F26D5B',
		destructiveForeground: '#1F0A07',
		success: '#5CCB8E',
		successSoft: '#173326',
		successSoftForeground: '#C9F0DA',
		warning: '#F5A524',
		border: '#3A3033',
		input: '#463A3E',
		ring: '#F0547F',
		sidebar: '#1C1719',
		sidebarForeground: '#B7A6AA',
		sidebarPrimary: '#F0547F',
		sidebarPrimaryForeground: '#1F0710',
		sidebarAccent: '#3A1621',
		sidebarAccentForeground: '#F8D6E0',
		sidebarBorder: '#3A3033',
		sidebarRing: '#F0547F'
	}
};

/** Spacing scale in pixels (4-point grid). */
export const space = {
	0: 0,
	1: 4,
	2: 8,
	3: 12,
	4: 16,
	5: 20,
	6: 24,
	8: 32,
	10: 40,
	12: 48
} as const;

/** Corner radius in pixels. */
export const radius = { sm: 6, md: 8, lg: 12, full: 9999 } as const;

export const typography = {
	fontSans: '"Inter Variable", Inter, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif',
	/** Headings and the wordmark. */
	fontHeading:
		'"Plus Jakarta Sans Variable", "Plus Jakarta Sans", "Inter Variable", Inter, "Segoe UI", sans-serif',
	fontMono: '"JetBrains Mono", "Cascadia Code", Menlo, Consolas, monospace',
	size: { xs: 12, sm: 14, base: 16, lg: 18, xl: 20, '2xl': 24, '3xl': 30 }
} as const;

/** Converts camelCase token names to CSS variable names. */
export function cssVarName(name: string): string {
	return `--${name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`;
}
