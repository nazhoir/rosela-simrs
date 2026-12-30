// SPDX-License-Identifier: AGPL-3.0-or-later

/** The badge colour of a triage level; 1 is the most urgent. */
export function levelTone(level: number | null | undefined) {
	if (level == null) return 'neutral';
	if (level <= 2) return 'danger';
	return level === 3 ? 'primary' : 'success';
}
