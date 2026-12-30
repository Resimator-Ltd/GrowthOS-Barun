import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { useRef } from 'react';

import { factsQuery, inboxQuery } from '../../api/inbox';
import { type CityMap, mapQuery } from '../../api/map';
import type { Choice, Facts, Inbox, OpenQuestion } from '../../api/questions';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { oldNews, type OldNews, useFocusAfterFailure, useNow } from '../../shell/page-parts';
import { dayName, fullDate, timeOf } from '../../shell/when';
import {
  AgentName,
  Banner,
  Button,
  EmptyState,
  Face,
  FigureStrip,
  ListRow,
  Loader,
  Question,
  Section,
  Skeleton,
  TodoList,
} from '../../ui';
import '../inbox/inbox.css';
import { NotUndone } from '../inbox/NotUndone';
import { HappeningNow } from '../map/HappeningNow';
import { AnswerHere, Done, Refused, useAnswering } from '../question/AnswerHere';
import './overview.css';

/** What waits, who works and what happens now, or what a first day looks like. */
export function Overview() {
  const now = useNow();
  const inbox = useQuery(inboxQuery);
  const facts = useQuery({ ...factsQuery, refetchInterval: ASK_EVERY });
  const city = useQuery({ ...mapQuery, refetchInterval: ASK_EVERY });
  const failed = !inbox.data && inbox.errorUpdateCount > 0;
  useFocusAfterFailure(failed);

  // The questions do not wait for the rest, once it is known that the rest did not come.
  if (inbox.data && (facts.data || facts.errorUpdateCount > 0)) {
    return (
      <Loaded
        inbox={inbox.data}
        facts={facts.data ?? null}
        city={city.data ?? null}
        now={now}
        old={oldNews(inbox, facts, city)}
      />
    );
  }
  if (failed) {
    return (
      <Page title={en.menu.overview} note={fullDate(now)} ownProblem>
        <Section>
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void inbox.refetch();
              void facts.refetch();
              void city.refetch();
            }}
          />
        </Section>
      </Page>
    );
  }
  return (
    <Page title={en.menu.overview} note={fullDate(now)} busy>
      <div className="go-withside">
        <div>
          <Section title={en.overview.waiting}>
            <Skeleton rows={2} faces />
          </Section>
          <Section>
            <div className="overview-loader">
              <Loader>{en.overview.opening}</Loader>
            </div>
          </Section>
        </div>
        <div>
          <Section title={en.overview.today}>
            <Skeleton rows={4} />
          </Section>
        </div>
      </div>
    </Page>
  );
}

function Loaded(props: {
  inbox: Inbox;
  facts: Facts | null;
  city: CityMap | null;
  now: Date;
  old: OldNews;
}) {
  const { inbox, facts, city, now, old } = props;
  const top = useRef<HTMLDivElement>(null);
  const { answer, undo, refused, done, next } = useAnswering(inbox, top);
  // Each part says what is true only before there is a business. The others come with their phases.
  const first = facts?.businesses === 0 ? facts : null;
  const quiet = [inbox.open, inbox.answeredToday, inbox.expired].every((one) => one.length === 0);
  const untouched = first !== null && quiet;
  const others = first ? [] : inbox.open.filter(({ id }) => id !== next?.id);
  // Before the first business the page says what will be here instead.
  const company = !first && city && city.businesses > 0 ? city : null;
  return (
    <Page
      title={en.menu.overview}
      old={old}
      note={untouched ? en.overview.firstDay : en.inbox.at(fullDate(now), timeOf(now))}
    >
      <div className="go-withside">
        <div>
          {!untouched && (
            <div ref={top} role="group" aria-label={en.overview.waiting} tabIndex={-1}>
              {refused && <Refused change={refused} />}
              <NotUndone inbox={inbox} now={now} onUndo={undo} />
              <Waiting
                inbox={inbox}
                next={next}
                now={now}
                planned={facts !== null && first === null}
                onAnswer={answer}
              />
            </div>
          )}
          {company && (
            <div className="overview-lined">
              <KeyNumbers city={company} />
            </div>
          )}
          {first && <FirstDay waiting={inbox.open.length} facts={first} lined={!untouched} />}
        </div>
        <div>
          {first && <NothingPlanned />}
          {first?.chief && <Chief {...first.chief} />}
          {others.length > 0 && <ToDo others={others} />}
          {company && <Now city={company} />}
        </div>
      </div>
      {done && <Done answered={done} onUndo={undo} />}
    </Page>
  );
}

/** Those that have a source. Revenue, the way to a goal and what the models cost come later (F28). */
function KeyNumbers({ city }: { city: CityMap }) {
  const all = [
    ...city.production,
    ...city.others,
    ...city.industries.flatMap(({ businesses }) => businesses),
  ];
  // It has customers from the stage of selling on.
  const live = all.filter(({ stage }) => stage === 'Selling' || stage === 'Growing');
  const working = live.reduce((sum, one) => sum + one.working, 0);
  return (
    <Section title={en.overview.keyNumbers}>
      <FigureStrip
        columns={2}
        items={[
          {
            label: en.overview.agents,
            value: String(city.working),
            note: en.overview.inLive(working),
          },
          {
            label: en.overview.businesses,
            value: String(city.businesses),
            note: en.overview.live(live.length),
          },
        ]}
      />
    </Section>
  );
}

/** The other decisions. Reminders and dates come with the calendar. */
function ToDo({ others }: { others: OpenQuestion[] }) {
  const navigate = useNavigate();
  return (
    <Section title={en.overview.toDo}>
      <TodoList
        items={others.map(({ id, question, about }) => ({
          id,
          title: question,
          note: about.name,
          question: true,
        }))}
        onOpen={(id) => {
          void navigate({ to: '/inbox/$questionId', params: { questionId: String(id) } });
        }}
      />
    </Section>
  );
}

function Now({ city }: { city: CityMap }) {
  const navigate = useNavigate();
  return (
    <HappeningNow
      map={city}
      action={
        <Button
          variant="plain"
          size="sm"
          onClick={() => {
            void navigate({ to: '/map' });
          }}
        >
          {en.menu.map}
        </Button>
      }
    />
  );
}

function Waiting(props: {
  inbox: Inbox;
  next: OpenQuestion | undefined;
  now: Date;
  /** Whether there can be a plan that agents carry on with. */
  planned: boolean;
  onAnswer: (id: string, choice: Choice) => void;
}) {
  const { inbox, next, now, planned, onAnswer } = props;
  const navigate = useNavigate();
  const openInbox = (label: string) => (
    <Button
      size="sm"
      onClick={() => {
        void navigate({ to: '/inbox' });
      }}
    >
      {label}
    </Button>
  );
  if (!next) {
    return (
      <Section
        title={en.overview.waiting}
        {...(planned && { note: en.overview.carryOn })}
        action={openInbox(en.overview.seeAnswers)}
      >
        <Question
          answered={en.overview.nothingWaits(
            inbox.answeredToday.filter(
              ({ answeredAt }) => dayName(answeredAt, now) === en.time.today,
            ).length,
          )}
        />
      </Section>
    );
  }

  const [oldest = next.askedAt] = inbox.open
    .map(({ askedAt }) => askedAt)
    .sort((one, other) => Date.parse(one) - Date.parse(other));
  const day = dayName(oldest, now);
  return (
    <Section
      title={en.overview.waiting}
      note={en.overview.decisions(inbox.open.length, day === en.time.today ? timeOf(oldest) : day)}
      action={openInbox(en.overview.openInbox)}
    >
      <AnswerHere question={next} onAnswer={onAnswer} wide />
    </Section>
  );
}

/** R1-Overview-FirstDay. */
function FirstDay({ waiting, facts, lined }: { waiting: number; facts: Facts; lined: boolean }) {
  const navigate = useNavigate();
  const { chief, agentsWorking } = facts;
  return (
    <div className={lined ? 'overview-lined' : undefined}>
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
      <Section title={en.overview.doFirst} note={en.overview.doFirstNote}>
        <ListRow
          icon="plug"
          title={en.overview.calendar}
          note={en.overview.calendarNote}
          onClick={() => {
            void navigate({ to: '/calendar' });
          }}
        />
        <ListRow
          icon="money"
          title={en.overview.budget}
          note={en.overview.budgetNote}
          onClick={() => {
            void navigate({ to: '/finances' });
          }}
        />
        <ListRow
          icon="ideas"
          title={en.overview.whereToLook}
          note={en.overview.whereToLookNote}
          onClick={() => {
            void navigate({ to: '/ideas' });
          }}
        />
      </Section>
      <Section title={en.overview.willSee}>
        <FigureStrip
          items={[
            { label: en.overview.moneyIn, value: '€0', note: en.overview.moneyInNote },
            {
              label: en.overview.agents,
              value: String(agentsWorking),
              ...(chief && { note: en.overview.isHere(chief.name, chief.role) }),
            },
            { label: en.overview.businesses, value: '0', note: en.overview.businessesNote },
            {
              label: en.overview.waiting,
              value: String(waiting),
              note: en.overview.waitingNote,
            },
          ]}
        />
      </Section>
    </div>
  );
}

function NothingPlanned() {
  const navigate = useNavigate();
  return (
    <Section title={en.overview.today}>
      <EmptyState title={en.overview.nothingPlanned} icon="calendar">
        {en.overview.nothingPlannedText}
      </EmptyState>
      {/* Quiet, because a page has one blue button (F7). */}
      <div className="overview-calendar">
        <Button
          variant="quiet"
          onClick={() => {
            void navigate({ to: '/calendar' });
          }}
        >
          {en.overview.openCalendar}
        </Button>
      </div>
    </Section>
  );
}

function Chief({ name, role, face }: NonNullable<Facts['chief']>) {
  const navigate = useNavigate();
  return (
    <Section title={en.overview.chief}>
      <div className="question-who">
        <Face name={name} size="md" {...(face && { src: face })} />
        <div>
          <AgentName name={name} role={role} />
          <p className="ty-small inbox-soft">{en.overview.readyToPlan}</p>
        </div>
      </div>
      <div className="overview-ask">
        <Button
          variant="quiet"
          icon="ask"
          onClick={() => {
            void navigate({ to: '/ask' });
          }}
        >
          {en.asking.ask(name)}
        </Button>
      </div>
    </Section>
  );
}
