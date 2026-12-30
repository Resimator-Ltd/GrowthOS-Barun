import { useNavigate } from '@tanstack/react-router';

import type { CityMap } from '../../api/map';
import { en } from '../../messages/en';
import { ListRow } from '../../ui';

/** What waits for the owner. Each row opens its question. */
export function Decisions({ of }: { of: CityMap['decisions'] }) {
  const navigate = useNavigate();
  if (of.length === 0) return <p className="ty-small inbox-soft">{en.map.nothingWaits}</p>;
  return of.map(({ id, question, about }) => (
    <div key={id} className="map-decision">
      <ListRow
        title={question}
        note={about}
        onClick={() => {
          void navigate({ to: '/inbox/$questionId', params: { questionId: id } });
        }}
      />
    </div>
  ));
}
