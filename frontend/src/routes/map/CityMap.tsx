import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { type ChangeEvent, useRef, useState } from 'react';

import { type CityMap as City, mapQuery } from '../../api/map';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure } from '../../shell/page-parts';
import { Banner, Button, Count, EmptyState, Icon, Loader, SearchField, Section } from '../../ui';
import { BusinessCard } from './BusinessCard';
import { Decisions } from './Decisions';
import { HappeningNow } from './HappeningNow';
import './map.css';
import { find, type Place, placesOf } from './search';

/** The city as a list (R2-Map-List). The city itself comes in a later phase (Q13). */
export function CityMap() {
  const known = useQuery({ ...mapQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  useFocusAfterFailure(failed);

  if (data) return <Loaded map={data} old={oldNews(known)} />;
  if (failed) {
    return (
      <Page title={en.menu.map} ownProblem>
        <Section>
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          />
        </Section>
      </Page>
    );
  }
  return (
    <Page title={en.menu.map} busy>
      <Section>
        <div className="map-loader">
          <Loader>{en.overview.opening}</Loader>
        </div>
      </Section>
    </Page>
  );
}

function Loaded({ map, old }: { map: City; old: OldNews }) {
  const [letters, setLetters] = useState('');
  const search = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const places = find(placesOf(map), letters);
  const { businesses, decisions } = map;
  return (
    <Page title={en.menu.map} old={old}>
      <div className="go-withside">
        <div>
          <Section>
            <div ref={search} className="map-search">
              <SearchField
                label={en.map.find}
                placeholder={en.map.find}
                value={letters}
                onChange={(event: ChangeEvent<HTMLInputElement>) => {
                  setLetters(event.target.value);
                }}
              />
            </div>
          </Section>
          {businesses === 0 && letters.trim() === '' && (
            <Section>
              <EmptyState
                title={en.overview.emptyCity}
                icon="city"
                action={en.overview.lookForIdeas}
                onAction={() => {
                  void navigate({ to: '/ideas' });
                }}
              >
                {en.overview.emptyCityText}
              </EmptyState>
            </Section>
          )}
          {places.map((place) => (
            <PlaceRow key={place.key} place={place} />
          ))}
          <div role="status">
            {places.length === 0 && (
              <Section>
                <EmptyState
                  title={en.map.nothingFound(letters.trim())}
                  icon="search"
                  action={en.map.clear}
                  onAction={() => {
                    setLetters('');
                    // This button goes, so the keyboard goes on in the field.
                    search.current?.querySelector('input')?.focus();
                  }}
                >
                  {en.map.nothingFoundText}
                </EmptyState>
              </Section>
            )}
          </div>
        </div>
        <div>
          <Section title={en.map.decisions(decisions.length)}>
            <Decisions of={decisions} />
          </Section>
          <HappeningNow map={map} />
        </div>
      </div>
    </Page>
  );
}

function PlaceRow({ place }: { place: Place }) {
  const { icon, name, text, questions, to, wide, businesses } = place;
  const navigate = useNavigate();
  return (
    <section className="go-section" aria-label={name}>
      <div className="go-shead map-place">
        <Icon name={icon} />
        <div>
          <div className="map-name">
            <h2>{name}</h2>
            <Count value={questions} />
          </div>
          <p>{text}</p>
        </div>
        {to !== '' && (
          <div className="map-open">
            <Button
              size="sm"
              aria-label={en.map.openPlace(name)}
              onClick={() => {
                void navigate({ to });
              }}
            >
              {en.map.open}
            </Button>
          </div>
        )}
      </div>
      {businesses.length > 0 && (
        <ul className={wide ? 'map-cards map-wide' : 'map-cards'}>
          {businesses.map((business) => (
            <li key={business.id}>
              <BusinessCard business={business} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
