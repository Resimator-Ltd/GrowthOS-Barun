import type { CityMap, MapBusiness } from '../../api/map';
import { en } from '../../messages/en';

/** One place in the city. */
export interface Place {
  key: string;
  icon: string;
  name: string;
  text: string;
  /** How many questions wait for the owner there. */
  questions: number;
  to: string;
  /** Two beside each other instead of three, as in the frame. */
  wide?: boolean;
  businesses: MapBusiness[];
}

const waiting = (businesses: MapBusiness[]) =>
  businesses.reduce((sum, { questions }) => sum + questions, 0);

/** Every place in the city, in the order of R2-Map-List. */
export function placesOf(map: CityMap): Place[] {
  const { production, industries, others, headquarters, decisions } = map;
  const plain = { questions: 0, businesses: [] };
  // A shared team is known by its name only.
  const about = (name: string) => decisions.filter((one) => one.about === name).length;
  return [
    {
      ...plain,
      key: 'ideas',
      icon: 'factory',
      name: en.map.ideas,
      text: en.map.ideasText,
      questions: about(en.map.ideas),
      to: '/ideas',
    },
    {
      ...plain,
      key: 'lab',
      icon: 'lab',
      name: en.map.lab,
      text: en.map.labText,
      questions: about(en.map.lab),
      to: '/lab',
    },
    {
      key: 'production',
      icon: 'production',
      name: en.map.production,
      text: en.map.productionText(production.length),
      questions: waiting(production),
      to: '/production',
      businesses: production,
    },
    ...industries.map(({ id, name, businesses }) => ({
      key: id,
      icon: 'city',
      name,
      text: en.map.businesses(businesses.length),
      questions: waiting(businesses),
      to: `/industry/${id}`,
      wide: true,
      businesses,
    })),
    ...(others.length > 0
      ? [
          {
            key: 'others',
            icon: 'city',
            name: en.map.others,
            text: en.map.businesses(others.length),
            questions: waiting(others),
            to: '',
            wide: true,
            businesses: others,
          },
        ]
      : []),
    {
      ...plain,
      key: 'headquarters',
      icon: 'headquarters',
      name: en.map.headquarters,
      text: en.map.headquartersText(headquarters.chief, headquarters.agents),
      questions: headquarters.questions,
      to: '/agents',
    },
    {
      ...plain,
      key: 'private',
      icon: 'private',
      name: en.map.private,
      text: en.map.privateText,
      to: '/private',
    },
  ];
}

/** The places that have these letters in their name, with all their businesses, and the others with only
 * the businesses that have them. */
export function find(places: Place[], letters: string): Place[] {
  const wanted = letters.trim().toLowerCase();
  if (wanted === '') return places;
  const has = (text: string | null) => (text ?? '').toLowerCase().includes(wanted);
  return places.flatMap((place) => {
    if (has(place.name)) return [place];
    const businesses = place.businesses.filter(({ name, line }) => has(name) || has(line));
    return businesses.length > 0 ? [{ ...place, businesses }] : [];
  });
}
