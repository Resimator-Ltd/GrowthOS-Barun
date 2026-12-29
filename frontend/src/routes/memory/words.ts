import type { Audience, MemoryKind, OneMemory } from '../../api/memory';
import { en } from '../../messages/en';
import { sinceDay } from '../../shell/when';

export const kinds: MemoryKind[] = ['you', 'fact', 'event', 'method', 'lesson'];

/** Where it comes from, who wrote it and when. */
export function sourceOf({ source }: OneMemory, now: Date): string {
  const { label, by, date } = source;
  const day = sinceDay(date, now);
  return by ? en.memory.writtenBy(label, by.name, by.role, day) : en.memory.yours(label, day);
}

/** Who uses it. */
export function usedBy({ kind, name }: Audience): string {
  switch (kind) {
    case 'agent':
      return en.memory.only(name ?? '');
    case 'business':
      return en.memory.everyoneIn(name ?? '');
    case 'role':
      return en.memory.every(name ?? '');
    case 'all':
      return en.memory.everyone;
  }
}

/** Those with these letters in their words, their source or the name of who wrote or uses them. */
export function find(all: OneMemory[], letters: string): OneMemory[] {
  const wanted = letters.trim().toLowerCase();
  if (wanted === '') return all;
  return all.filter(({ text, source, usedBy: { name } }) =>
    [text, source.label, source.by?.name, source.by?.role, name].some((words) =>
      words?.toLowerCase().includes(wanted),
    ),
  );
}
