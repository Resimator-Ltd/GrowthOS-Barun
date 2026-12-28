import { useCallback, useSyncExternalStore } from 'react';

import type { Look } from '../api/settings';

const outside = '(prefers-color-scheme: dark)';

/** Whether it is night on the page. "auto" follows the device, also while the page is open. */
export function useNight(look: Look): boolean {
  const follow = useCallback(
    (changed: () => void) => {
      if (look !== 'auto') return () => undefined;
      const device = window.matchMedia(outside);
      device.addEventListener('change', changed);
      return () => {
        device.removeEventListener('change', changed);
      };
    },
    [look],
  );
  return useSyncExternalStore(follow, () =>
    look === 'auto' ? window.matchMedia(outside).matches : look === 'night',
  );
}
