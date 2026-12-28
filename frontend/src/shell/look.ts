import { useMutation, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect, useState, useSyncExternalStore } from 'react';

import { changeLook, type Look, type OwnerSettings, settingsQuery } from '../api/settings';

const outside = '(prefers-color-scheme: dark)';

/** Whether it is night on the page. "auto" follows the device, also while the page is open. */
function useNight(look: Look): boolean {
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

const memory = 'look';

/** For when someone leaves: whoever comes next has a look of their own. */
export function forgetLook() {
  window.localStorage.removeItem(memory);
}

/** The look of the last visit, for the moment before the server answers. */
function lastLook(): Look {
  const kept = window.localStorage.getItem(memory);
  return kept === 'night' || kept === 'auto' ? kept : 'day';
}

const changes = ['look'];

/** Day or night, and the switch between them. `kept` is what the server has.
 *
 * A choice shows at once and never pretends to be the server's. Choices go to the server one after
 * the other. When the last one is through, the page shows what the server has, whatever that is. */
export function useLook(kept: OwnerSettings | undefined) {
  const client = useQueryClient();
  const [chosen, setChosen] = useState<Look | null>(null);
  const [failed, setFailed] = useState<{ at: number; error: Error } | null>(null);
  const { mutate } = useMutation({
    mutationKey: changes,
    scope: { id: 'look' },
    networkMode: 'always',
    mutationFn: changeLook,
    onSuccess: async (settings) => {
      if (client.getQueryData(settingsQuery.queryKey)) {
        // An answer to an older question may still be on its way, and must not count any more.
        await client.cancelQueries(settingsQuery);
      } else {
        // The page itself waits for its first answer, so that one has to come. It may fail.
        await client.query({ ...settingsQuery, staleTime: 'static' }).catch(() => undefined);
      }
      client.setQueryData(settingsQuery.queryKey, settings);
    },
    onError: (error) => {
      setFailed({ at: Date.now(), error });
    },
    onSettled: () => {
      // This one is still counted, so one means that it was the last.
      if (client.isMutating({ mutationKey: changes }) === 1) setChosen(null);
    },
  });

  useEffect(() => {
    if (kept) window.localStorage.setItem(memory, kept.look);
  }, [kept]);

  const night = useNight(chosen ?? kept?.look ?? lastLook());
  const change = () => {
    const look = night ? 'day' : 'night';
    setChosen(look);
    mutate(look);
  };
  return { night, change, failed };
}
