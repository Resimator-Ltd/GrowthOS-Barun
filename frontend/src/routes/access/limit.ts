import { accessQuery, type Access, type ModelProvider, setLimit } from '../../api/access';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { wholeNumber } from '../../shell/number';
import { useToast } from '../../shell/page-parts';
import { limitOf } from '../models/words';

/** The server takes no larger one, in whole euros. */
const LARGEST = 10_000_000;

export const signOf = (currency: string) =>
  new Intl.NumberFormat('en-GB', { style: 'currency', currency })
    .formatToParts(0)
    .find(({ type }) => type === 'currency')?.value ?? currency;

/** The limit that was written, in cents, or what is wrong with it. */
export function readLimit(written: string, currency: string): number | string {
  const whole = wholeNumber(written);
  if (whole === null) return en.access.wholeLimit;
  if (whole > LARGEST) return en.access.limitTooLarge(limitOf(LARGEST * 100, currency));
  return whole * 100;
}

/** Saves what a provider may cost, and says for a moment that it is saved. `say` puts something newer in that place. */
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

  return { busy, saved, save, say: setSaved };
}
