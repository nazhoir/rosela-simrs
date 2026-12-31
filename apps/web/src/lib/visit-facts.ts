// SPDX-License-Identifier: AGPL-3.0-or-later
// Who a visit is about, for pages that fill forms. Clinical staff read it
// from the medical record; the front office, which has no access to the
// record, from the visit and the patient.
import { errorText } from '@rosela/i18n';
import { api } from '#lib/api.js';
import { session } from '#lib/session.svelte.js';

export interface VisitFacts {
	patient: { full_name: string; mrn: string; sex: string; birth_date: string };
	visit: { age_years: number; unit_name: string; visit_date: string };
	editable: boolean;
	vitals: Partial<Record<string, unknown>> | undefined;
}

export async function visitFacts(
	visitId: string
): Promise<{ facts: VisitFacts; failure: null } | { facts: null; failure: string }> {
	const facility_id = session.facilityId!;
	const path = { facility_id, visit_id: visitId };
	if (session.can('emr.record.read')) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/record',
			{ params: { path } }
		);
		return data
			? { facts: { ...data, vitals: data.vitals[0] }, failure: null }
			: { facts: null, failure: errorText(error) };
	}
	const visit = await api.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}', {
		params: { path }
	});
	if (!visit.data) return { facts: null, failure: errorText(visit.error) };
	const patient = await api.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}', {
		params: { path: { facility_id, patient_id: visit.data.patient_id } }
	});
	if (!patient.data) return { facts: null, failure: errorText(patient.error) };
	return {
		facts: {
			patient: patient.data,
			visit: visit.data,
			editable: visit.data.status !== 'cancelled',
			vitals: undefined
		},
		failure: null
	};
}
