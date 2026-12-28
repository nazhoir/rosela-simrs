// SPDX-License-Identifier: AGPL-3.0-or-later
import { colors, radius, space } from '@rosela/tokens';
import { useColorScheme } from 'react-native';

export function usePalette() {
	return colors[useColorScheme() === 'dark' ? 'dark' : 'light'];
}

export { radius, space };
