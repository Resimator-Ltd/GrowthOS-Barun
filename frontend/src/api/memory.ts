import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];
export type MemoryPage = Schemas['MemoryPage'];
export type OneMemory = Schemas['OneMemory'];
export type MemoryKind = Schemas['MemoryKind'];
export type Audience = Schemas['Audience'];
export type Follower = Schemas['Follower'];

/** What the company knows. */
export const memoryQuery = queryOptions({
  queryKey: ['memory'],
  queryFn: async (): Promise<MemoryPage> => use(await ask(api.GET('/api/v1/memory'))),
  retry: false,
  networkMode: 'always',
});

const at = (id: string) => ({ params: { path: { id } } });

export async function correct(id: string, text: string): Promise<MemoryPage> {
  return use(await ask(api.PATCH('/api/v1/memory/{id}', { ...at(id), body: { text } })));
}

export async function remove(id: string): Promise<MemoryPage> {
  return use(await ask(api.DELETE('/api/v1/memory/{id}', at(id))));
}

export async function restore(id: string): Promise<MemoryPage> {
  return use(await ask(api.POST('/api/v1/memory/{id}/restore', at(id))));
}

/** The other one of the two is deleted. */
export async function isRight(id: string, other: string): Promise<MemoryPage> {
  return use(await ask(api.POST('/api/v1/memory/{id}/right', { ...at(id), body: { other } })));
}

export async function bothAreRight(id: string, other: string): Promise<MemoryPage> {
  return use(await ask(api.POST('/api/v1/memory/{id}/both-right', { ...at(id), body: { other } })));
}

/** Saves what should be done differently after a task, and gives who follows it. */
export async function saveLesson(task: string, text: string, who: Follower): Promise<Audience> {
  const request = api.POST('/api/v1/tasks/{id}/lesson', { ...at(task), body: { text, who } });
  return use(await ask(request)).usedBy;
}
