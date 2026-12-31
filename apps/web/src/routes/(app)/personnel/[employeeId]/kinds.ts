// SPDX-License-Identifier: AGPL-3.0-or-later

export const careerKinds = [
	'position',
	'education',
	'pay_raise',
	'training',
	'research',
	'award',
	'warning'
] as const;

export const educations = [
	'primary',
	'junior_high',
	'senior_high',
	'diploma',
	'bachelor',
	'profession',
	'master',
	'specialist',
	'doctorate'
] as const;

export const employments = [
	'permanent',
	'contract',
	'honorary',
	'part_time',
	'outsourced',
	'internship'
] as const;

export const taxStatuses = ['tk0', 'tk1', 'tk2', 'tk3', 'k0', 'k1', 'k2', 'k3'] as const;
