import type { OneModel, Spent } from '../../api/models';
import { en } from '../../messages/en';

/** So many millionths of a cent are one euro. */
const WHOLE = 100_000_000;

/** In whole euros. Most calls cost less than a cent, so a little is not called nothing. */
function amountOf({ millionths, currency }: Spent): string {
  const money = new Intl.NumberFormat('en-GB', {
    style: 'currency',
    currency,
    maximumFractionDigits: 0,
  });
  if (millionths > 0 && millionths < WHOLE) return en.models.under(money.format(1));
  return money.format(millionths / WHOLE);
}

/** Two currencies stand side by side, because nobody can add them. */
export function amountsOf(spent: Spent[]): string {
  return en.models.and(...spent.map(amountOf));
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
