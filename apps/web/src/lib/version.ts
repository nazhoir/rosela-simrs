// SPDX-License-Identifier: AGPL-3.0-or-later
/** The release this web build belongs to, stamped by the release workflow. */
export const appVersion: string = import.meta.env.VITE_ROSELA_VERSION || 'dev';
