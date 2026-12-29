import { queryOptions } from '@tanstack/react-query';

import { ask } from './ask';
import { api } from './client';
import { use } from './inbox';
import type { components } from './schema';

type Schemas = components['schemas'];
export type CityMap = Schemas['Map'];
export type MapBusiness = Schemas['MapBusiness'];

/** The city as a list. */
export const mapQuery = queryOptions({
  queryKey: ['map'],
  queryFn: async (): Promise<CityMap> => use(await ask(api.GET('/api/v1/map'))),
  retry: false,
  networkMode: 'always',
});
