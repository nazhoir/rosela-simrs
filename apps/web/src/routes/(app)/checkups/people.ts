// SPDX-License-Identifier: AGPL-3.0-or-later

/** Reads a pasted list, one person a line: name, phone, employee number,
 * apart by a tab, a semicolon or a comma. */
export function readPeople(text: string) {
	return text
		.split(/\r?\n/)
		.map((line) => line.split(/[\t;,]/).map((cell) => cell.trim()))
		.filter(([name]) => name)
		.map(([full_name = '', phone, employee_no]) => ({
			full_name,
			phone: phone || undefined,
			employee_no: employee_no || undefined
		}));
}
