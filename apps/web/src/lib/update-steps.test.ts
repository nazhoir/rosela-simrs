// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import { updateSteps } from './update-steps';

test('the steps before the current one are done', () => {
	const steps = updateSteps('installing');
	expect(steps.map((s) => s.state)).toEqual([
		'done',
		'done',
		'done',
		'done',
		'now',
		'next',
		'next',
		'next'
	]);
});

test('going back replaces the steps', () => {
	expect(updateSteps('rolling_back')).toEqual([{ phase: 'rolling_back', state: 'now' }]);
});
