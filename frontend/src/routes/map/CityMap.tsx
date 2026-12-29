import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { type ChangeEvent, useRef, useState } from 'react';

import { type CityMap as City, type MapBusiness, mapQuery } from '../../api/map';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure } from '../../shell/page-parts';
import { timeOf } from '../../shell/when';
import {
  Activity,
  Banner,
  Button,
  Count,
  EmptyState,
  Health,
  Icon,
  ListRow,
  Loader,
  SearchField,
  Section,
} from '../../ui';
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

function Loaded({ map, old }: { map: City; old: OldNews | null }) {
  const [letters, setLetters] = useState('');
  const search = useRef<HTMLDivElement>(null);
  const navigate = useNavigate();
  const places = find(placesOf(map), letters);
  const { agents, working, businesses, decisions, now } = map;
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
            {decisions.length === 0 && <p className="ty-small inbox-soft">{en.map.nothingWaits}</p>}
            {decisions.map(({ id, question, about }) => (
              <div key={id} className="map-decision">
                <ListRow
                  title={question}
                  note={about}
                  onClick={() => {
                    void navigate({ to: '/inbox/$questionId', params: { questionId: id } });
                  }}
                />
              </div>
            ))}
          </Section>
          <Section title={en.map.now} note={en.map.agents(agents, businesses, agents - working)}>
            {now.length === 0 ? (
              <p className="ty-small inbox-soft">{en.map.nobodyNow}</p>
            ) : (
              <Activity
                items={now.map(({ name, role, title, business, since }) => ({
                  name,
                  role,
                  doing: business === null ? title : en.map.doing(title, business),
                  time: timeOf(since),
                }))}
              />
            )}
          </Section>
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
              <Card business={business} />
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

/** How far a business is or how much of it runs, and who does it. What stands still is not called running. */
function stateOf({ stage, running, agents, working, teams }: MapBusiness): [string, string] {
  const still = agents - working;
  if (running === 'none') return [en.map.stage[stage], en.map.agentsHere(agents, still)];
  if (agents > 0 && working === 0) return [en.map.allStill, en.map.teams(teams, 0)];
  return [en.map.running[running], en.map.teams(teams, still)];
}

/** The card of the design system, with its classes. That one calls a business good when nothing is known
 * about its health, and it has a line that would be empty. */
function Card({ business }: { business: MapBusiness }) {
  const { id, name, line, health, questions } = business;
  const navigate = useNavigate();
  const [state, rest] = stateOf(business);
  return (
    <button
      type="button"
      className="go-bcard"
      onClick={() => {
        void navigate({ to: '/business/$businessId', params: { businessId: id } });
      }}
    >
      <span className="go-bhead">
        {health && <Health state={health} mark />}
        <b>{name}</b>
        <Count value={questions} />
      </span>
      {line !== null && <span className="go-line">{line}</span>}
      <span className="go-run">
        <b>{state}</b> {rest}
      </span>
    </button>
  );
}
