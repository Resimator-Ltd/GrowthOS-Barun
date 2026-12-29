import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';

import { mapQuery } from '../../api/map';
import { en } from '../../messages/en';
import { NotBuilt } from '../../shell/Page';

/** An industry, whose page comes later (F5, F27). It has the name that it has on the map. */
export function NotBuiltIndustry({ id }: { id: string }) {
  const { data } = useQuery(mapQuery);
  const navigate = useNavigate();
  return (
    <NotBuilt
      title={data?.industries.find((one) => one.id === id)?.name ?? en.map.kind.industry}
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
