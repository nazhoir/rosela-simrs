// SPDX-License-Identifier: AGPL-3.0-or-later
class Theme {
	dark = $state(
		typeof document !== 'undefined' && document.documentElement.classList.contains('dark')
	);

	toggle() {
		this.dark = !this.dark;
		document.documentElement.classList.toggle('dark', this.dark);
		localStorage.setItem('rosela-theme', this.dark ? 'dark' : 'light');
	}
}

export const theme = new Theme();
