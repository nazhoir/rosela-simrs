// SPDX-License-Identifier: AGPL-3.0-or-later
const fmt = new Intl.DateTimeFormat('id-ID', {
	weekday: 'long',
	day: 'numeric',
	month: 'long',
	hour: '2-digit',
	minute: '2-digit',
	timeZone: 'Asia/Jakarta'
});

export function clock() {
	let now = $state(Date.now());
	$effect(() => {
		const id = setInterval(() => (now = Date.now()), 10_000);
		return () => clearInterval(id);
	});
	return {
		get text() {
			return `${fmt.format(now)} WIB`;
		}
	};
}
