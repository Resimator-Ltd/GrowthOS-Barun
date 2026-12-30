import type { OneModel, Spent } from '../../api/models';
import { en } from '../../messages/en';

/** So many millionths of a cent are one cent, and one euro. */
export const CENT = 1_000_000;
export const WHOLE = 100 * CENT;

/** In whole euros, or with cents. A little is not called nothing, because most calls cost less than a cent. */
export function amountOf({ millionths, currency }: Spent, decimals = 0): string {
  const money = new Intl.NumberFormat('en-GB', {
    style: 'currency',
    currency,
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
  const least = 1 / 10 ** decimals;
  if (millionths > 0 && millionths < WHOLE * least) return en.models.under(money.format(least));
  return money.format(millionths / WHOLE);
}

/** A limit is mostly in whole euros, and shows its cents when it has some. */
export function limitOf(cents: number, currency: string): string {
  return amountOf({ millionths: cents * CENT, currency }, cents % 100 === 0 ? 0 : 2);
}

/** Two currencies stand side by side, because nobody can add them. */
export function amountsOf(spent: Spent[], decimals = 0): string {
  return en.models.and(...spent.map((one) => amountOf(one, decimals)));
}

/** Two kinds of work are named by Growth OS and not by an agent, in a word that is too short to show. */
export function kindOf(kind: string): string {
  if (kind === 'answers') return en.models.answers;
  return kind === 'checking' ? en.models.checking : kind;
}

/** A word of an agent, such as "ad copy", at the beginning of a line. */
export const inFront = (kind: string) => kind.charAt(0).toUpperCase() + kind.slice(1);

/** What a model does. */
export function usedFor({ usedFor: kinds, isBackup, writes }: OneModel): string {
  const work = kinds.length > 0 ? inFront(kinds.map(kindOf).join(', ')) : null;
  let does: string = en.models.unused;
  if (work !== null) does = isBackup ? en.models.andBackup(work) : work;
  else if (isBackup) does = en.models.onlyBackup;
  return writes ? does : en.models.decides(does);
}
