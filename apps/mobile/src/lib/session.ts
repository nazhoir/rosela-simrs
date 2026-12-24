// SPDX-License-Identifier: AGPL-3.0-or-later
// The signed-in user and the active facility, shared by every screen. The
// facility choice is kept on the device; clinical data is not.
import type { Schemas } from '@rosela/api-client';
import * as SecureStore from 'expo-secure-store';
import { useEffect, useState } from 'react';
import { api } from './api';

const FACILITY_KEY = 'rosela.facility';

type State = { me: Schemas['Me'] | null; facilityId: string | null };
let state: State = { me: null, facilityId: null };
const listeners = new Set<(s: State) => void>();

function set(next: Partial<State>) {
	state = { ...state, ...next };
	for (const l of listeners) l(state);
}

/** Loads the user; picks the stored facility, or the first one. */
export async function loadMe(): Promise<{ error: unknown } | null> {
	const { data, error } = await api.GET('/api/v1/auth/me');
	if (!data) return { error };
	const stored = await SecureStore.getItemAsync(FACILITY_KEY);
	const ids = data.facilities.map((f) => f.facility.id);
	set({ me: data, facilityId: stored && ids.includes(stored) ? stored : (ids[0] ?? null) });
	return null;
}

export async function chooseFacility(id: string): Promise<void> {
	await SecureStore.setItemAsync(FACILITY_KEY, id);
	set({ facilityId: id });
}

export function clearSession() {
	set({ me: null, facilityId: null });
}

export function useSession() {
	const [s, setS] = useState(state);
	useEffect(() => {
		listeners.add(setS);
		return () => {
			listeners.delete(setS);
		};
	}, []);
	const facility = s.me?.facilities.find((f) => f.facility.id === s.facilityId) ?? null;
	return {
		me: s.me,
		facilityId: s.facilityId,
		facility,
		can: (permission: string) => facility?.permissions.includes(permission) ?? false
	};
}
