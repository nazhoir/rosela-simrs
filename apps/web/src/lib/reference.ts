// SPDX-License-Identifier: AGPL-3.0-or-later
// Reference lists of a facility that several pages pick from.
import type { Schemas } from '@rosela/api-client';
import { api } from './api.js';

const DOCTOR_KINDS: Schemas['Employee']['practitioner_kind'][] = [
	'doctor',
	'specialist',
	'dentist'
];

/** The units of one kind that are in use. */
export async function activeUnits(facility_id: string, kind: Schemas['Unit']['kind']) {
	const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/units', {
		params: { path: { facility_id } }
	});
	return { units: (data?.items ?? []).filter((u) => u.kind === kind && u.is_active), error };
}

/** Every unit in use, whatever its kind. */
export async function allUnits(facility_id: string): Promise<Schemas['Unit'][]> {
	const { data } = await api.GET('/api/v1/facilities/{facility_id}/units', {
		params: { path: { facility_id } }
	});
	return (data?.items ?? []).filter((u) => u.is_active);
}

/** The employees who work here now. */
export async function activeEmployees(facility_id: string): Promise<Schemas['Employee'][]> {
	const { data } = await api.GET('/api/v1/facilities/{facility_id}/employees', {
		params: { path: { facility_id }, query: {} }
	});
	return (data?.items ?? []).filter((e) => e.is_active);
}

export const isDoctor = (e: Schemas['Employee']) => DOCTOR_KINDS.includes(e.practitioner_kind);

/** The employees who can be a patient's doctor. */
export async function activeDoctors(facility_id: string): Promise<Schemas['Employee'][]> {
	return (await activeEmployees(facility_id)).filter(isDoctor);
}
