// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { menuItemOf } from './menu';

const home = '/';
const items = ['/', '/units', '/quality', '/reports', '/reports/pivot', '/settings/sso'];
const itemOf = (path: string) => menuItemOf(path, items, home);

test('a page of the menu belongs to its own item', () => {
	expect(itemOf('/')).toBe('/');
	expect(itemOf('/units')).toBe('/units');
	expect(itemOf('/settings/sso')).toBe('/settings/sso');
});

test('a page under a menu item belongs to that item', () => {
	expect(itemOf('/quality/report')).toBe('/quality');
	expect(itemOf('/quality/new/incident')).toBe('/quality');
});

test('the closest item wins when one is under another', () => {
	expect(itemOf('/reports')).toBe('/reports');
	expect(itemOf('/reports/pivot')).toBe('/reports/pivot');
	// Someone who may not open the other item gets the one they see.
	expect(menuItemOf('/reports/pivot', ['/', '/reports'], home)).toBe('/reports');
});

test('a page outside every item belongs to none, not to the home page', () => {
	expect(itemOf('/patients/1')).toBeUndefined();
	// The same start of a name is not the same place.
	expect(itemOf('/units-archive')).toBeUndefined();
});

test('the app may be served under a folder', () => {
	const served = ['/rosela', '/rosela/units'];
	expect(menuItemOf('/rosela/units/1', served, '/rosela')).toBe('/rosela/units');
	expect(menuItemOf('/rosela/patients/1', served, '/rosela')).toBeUndefined();
});
