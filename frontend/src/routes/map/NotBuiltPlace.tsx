import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';

import { mapQuery } from '../../api/map';
import { en } from '../../messages/en';
import { NotBuilt } from '../../shell/Page';

/** A place on the map whose page comes later (F5, F27). It has the name that it has there. */
export function NotBuiltPlace({ kind, id }: { kind: 'industry' | 'business'; id: string }) {
  const { data } = useQuery(mapQuery);
  const navigate = useNavigate();
  const businesses = data && [
    ...data.production,
    ...data.others,
    ...data.industries.flatMap((industry) => industry.businesses),
  ];
  const all = kind === 'industry' ? data?.industries : businesses;
  return (
    <NotBuilt
      title={all?.find((one) => one.id === id)?.name ?? en.map.kind[kind]}
      icon="city"
      back={{
        label: en.menu.map,
        onBack: () => {
          void navigate({ to: '/map' });
        },
      }}
    />
  );
}
