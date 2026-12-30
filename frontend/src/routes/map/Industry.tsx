import { useQuery } from '@tanstack/react-query';
import { Navigate, useNavigate } from '@tanstack/react-router';

import { type CityMap, type MapBusiness, mapQuery } from '../../api/map';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews } from '../../shell/page-parts';
import { Banner, Loader, Section } from '../../ui';
import { BusinessCard, stateOf } from './BusinessCard';
import { Decisions } from './Decisions';
import { AtWork } from './HappeningNow';
import './map.css';

/** One industry (R2-Industry-Plain). The map knows all that it shows, so it asks for nothing else. */
export function Industry({ id }: { id: string }) {
  const known = useQuery({ ...mapQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  const navigate = useNavigate();
  const industry = data?.industries.find((one) => one.id === id);

  // An old link leads where every address without a page leads (F21). One that came since the last look at the
  // map is on its way.
  if (data && !industry && !known.isFetching) return <Navigate to="/overview" replace />;
  return (
    <Page
      title={industry?.name ?? en.map.kind.industry}
      icon="city"
      {...(industry && { note: noteOf(industry.businesses) })}
      back={{
        label: en.map.wholeCity,
        onBack: () => {
          void navigate({ to: '/map' });
        },
      }}
      busy={!industry && !failed}
      {...(data ? { old: oldNews(known) } : { ownProblem: true })}
    >
      {data && industry && <Loaded map={data} businesses={industry.businesses} />}
      {failed && (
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
      )}
      {!industry && !failed && (
        <Section>
          <div className="map-loader">
            <Loader>{en.overview.opening}</Loader>
          </div>
        </Section>
      )}
    </Page>
  );
}

function noteOf(businesses: MapBusiness[]): string {
  // With somebody who stands still it does not run fully, whatever was once set up.
  const running = businesses.filter(
    (one) => stateOf(one)[0] === en.map.running.fully && one.working === one.agents,
  );
  return en.map.fullyRunning(businesses.length, running.length);
}

function Loaded({ map, businesses }: { map: CityMap; businesses: MapBusiness[] }) {
  const isHere = (id: string | null | undefined) => businesses.some((one) => one.id === id);
  const now = map.now.filter(({ business }) => isHere(business?.id));
  return (
    <div className="go-withside map-industry">
      <div>
        <Section title={en.map.itsBusinesses}>
          <ul className="map-cards map-wide">
            {businesses.map((business) => (
              <li key={business.id}>
                <BusinessCard
                  business={business}
                  withWork={now.find((one) => one.business?.id === business.id) ?? null}
                />
              </li>
            ))}
          </ul>
        </Section>
      </div>
      <div>
        <Section title={en.map.inIndustry}>
          <Decisions of={map.decisions.filter(({ business }) => isHere(business))} />
        </Section>
        <Section title={en.map.now}>
          <AtWork now={now} />
        </Section>
      </div>
    </div>
  );
}
