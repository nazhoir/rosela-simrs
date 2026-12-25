// SPDX-License-Identifier: AGPL-3.0-or-later
import { config, sharedPackageRules } from '@rosela/config/eslint';

export default [...config(), { files: ['src/**/*.ts'], ...sharedPackageRules }];
