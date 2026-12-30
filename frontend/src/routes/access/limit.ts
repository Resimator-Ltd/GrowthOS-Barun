import { accessQuery, type Access, type ModelProvider, setLimit } from '../../api/access';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { useToast } from '../../shell/page-parts';
import { limitOf } from '../models/words';

/** Saves what a provider may cost, and says for a moment that it is saved. */
export function useLimit() {
  const { busy, tell } = useTell<Access>(accessQuery.queryKey);
  const [saved, setSaved] = useToast<string>();

  /** Gives what is wrong, or null. */
  async function save({ id, name, currency }: ModelProvider, cents: number) {
    setSaved(null);
    const why = await tell(setLimit(id, cents), ({ providers }) =>
      providers.some((one) => one.id === id && one.limit?.cents === cents),
    );
    if (why) {
      return why.certain ? en.access.limitNotSaved(why.text) : en.access.limitMaybeNot(why.text);
    }
    setSaved(en.access.limitSaved(name, limitOf(cents, currency)));
    return null;
  }

  return { busy, saved, save };
}
