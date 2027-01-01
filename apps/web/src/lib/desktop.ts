// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * The desktop app's mode and its single-PC server. The desktop shell sets
 * `window.__ROSELA_DESKTOP__` before this code runs: the mode chosen on
 * this computer and the API address that goes with it. In a browser there
 * is no such object and none of this applies.
 */
type Invoke = (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;

export type DesktopMode = 'local' | 'remote';

type Boot = {
	mode: DesktopMode | null;
	api_url: string | null;
	default_server_url: string | null;
	version: string;
};

const boot: Boot | null =
	typeof window === 'undefined'
		? null
		: ((window as unknown as { __ROSELA_DESKTOP__?: Boot }).__ROSELA_DESKTOP__ ?? null);

function invoke(): Invoke {
	const internals = (window as unknown as { __TAURI_INTERNALS__?: { invoke: Invoke } })
		.__TAURI_INTERNALS__;
	if (!internals) throw new Error('Hanya tersedia di aplikasi desktop.');
	return internals.invoke;
}

/** True in any desktop app, also one that got its mode at build time. */
export const isDesktopApp =
	typeof window !== 'undefined' &&
	(window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ !== undefined;

export const desktop = {
	/** True inside a desktop app that sets its mode at run time. */
	present: boot !== null,
	mode: boot?.mode ?? null,
	/** The API address for this mode, or null to use the build's own. */
	apiUrl: boot?.api_url ?? null,
	defaultServerUrl: boot?.default_server_url ?? null,
	version: boot?.version ?? null,
	/** True when this computer runs the server itself. */
	isLocal: boot?.mode === 'local',
	/** True when a mode still has to be chosen. */
	needsMode: boot !== null && boot.mode === null
};

export type LocalStatus = {
	state: 'starting' | 'ready' | 'failed' | 'stopped';
	error: string | null;
	needs_setup: boolean;
	setup_token: string | null;
	data_dir: string;
	backup_dir: string;
};

export type Backup = {
	file_name: string;
	path: string;
	/** Seconds since 1970. */
	created_at: number;
	size_bytes: number;
};

export type LocalSettings = {
	backup_dir: string | null;
	keep_backups: number;
	daily_backup: boolean;
};

/** Saves the mode and starts the app again in it. */
export function chooseMode(mode: DesktopMode, serverUrl?: string): Promise<void> {
	return invoke()('set_mode', { mode, serverUrl: serverUrl ?? null }) as Promise<void>;
}

export function restartApp(): Promise<void> {
	return invoke()('restart_app') as Promise<void>;
}

export const localServer = {
	status: () => invoke()('local_status') as Promise<LocalStatus>,
	backups: () => invoke()('local_backups') as Promise<Backup[]>,
	backupNow: () => invoke()('local_backup_now') as Promise<Backup>,
	/** Replaces all data with the backup; the app starts again. */
	restore: (fileName: string) => invoke()('local_restore', { fileName }) as Promise<void>,
	settings: () => invoke()('local_settings') as Promise<LocalSettings>,
	saveSettings: (settings: LocalSettings) =>
		invoke()('local_save_settings', { settings }) as Promise<void>,
	pickBackupDir: () => invoke()('local_pick_backup_dir') as Promise<string | null>
};

/** Readable size of a backup file. */
export function formatSize(bytes: number): string {
	if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
	if (bytes >= 1024 ** 2) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
	return `${Math.max(1, Math.round(bytes / 1024))} KB`;
}
