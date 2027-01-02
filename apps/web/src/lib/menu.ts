// SPDX-License-Identifier: AGPL-3.0-or-later

/**
 * The side menu item that the page at `path` belongs to: its own, or else
 * the closest one above it ('/quality' for '/quality/report'). Every page is
 * under `home`, so that item only stands for itself.
 */
export function menuItemOf(
	path: string,
	items: readonly string[],
	home: string
): string | undefined {
	let closest: string | undefined;
	for (const item of items) {
		const belongs = path === item || (item !== home && path.startsWith(`${item}/`));
		if (belongs && item.length > (closest?.length ?? 0)) closest = item;
	}
	return closest;
}
