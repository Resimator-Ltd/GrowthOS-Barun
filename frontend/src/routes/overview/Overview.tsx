import { useQuery } from '@tanstack/react-query';
import { useNavigate } from '@tanstack/react-router';
import { useRef } from 'react';

import { useChanges } from '../../api/changes';
import { factsQuery, inboxQuery } from '../../api/inbox';
import type { Choice, Facts, Inbox } from '../../api/inbox-contract';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import { goOnAt, useFocusAfterFailure, useNow, useToast } from '../../shell/page-parts';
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
  Toast,
} from '../../ui';
import '../inbox/inbox.css';
import '../question/question.css';
import './overview.css';

/** The first slice of Overview: what waits, and what a first day looks like (step 1.10). */
export function Overview() {
  const now = useNow();
  const inbox = useQuery(inboxQuery);
  const facts = useQuery({ ...factsQuery, refetchInterval: ASK_EVERY });
  const failed = [inbox, facts].some((one) => !one.data && one.errorUpdateCount > 0);
  useFocusAfterFailure(failed);

  if (inbox.data && facts.data) {
    return <Loaded inbox={inbox.data} facts={facts.data} now={now} />;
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
              for (const one of [inbox, facts]) if (!one.data) void one.refetch();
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

function Loaded({ inbox, facts, now }: { inbox: Inbox; facts: Facts; now: Date }) {
  const changes = useChanges();
  const [answered, setAnswered] = useToast<string>();
  const top = useRef<HTMLDivElement>(null);

  // What is pressed goes. Not to the next question: a key that is held down would answer it.
  async function answer(id: string, choice: Choice) {
    goOnAt(top.current);
    setAnswered(null);
    if (await changes.answer(id, choice)) setAnswered(id);
  }
  async function undo(id: string) {
    goOnAt(top.current);
    setAnswered(null);
    await changes.undo(id);
  }

  // Each part says what is true only before there is a business. The others come with their phases.
  const first = facts.businesses === 0;
  const quiet = inbox.open.length === 0 && inbox.answeredToday.length === 0;
  const done = inbox.answeredToday.find(({ id }) => id === answered);
  return (
    <Page
      title={en.menu.overview}
      note={first && quiet ? en.overview.firstDay : en.inbox.at(fullDate(now), timeOf(now))}
    >
      <div className="go-withside">
        <div>
          {!quiet && (
            <div ref={top} role="group" aria-label={en.overview.waiting} tabIndex={-1}>
              <Waiting
                inbox={inbox}
                now={now}
                onAnswer={(id, choice) => {
                  void answer(id, choice);
                }}
              />
            </div>
          )}
          {first && <FirstDay waiting={inbox.open.length} facts={facts} lined={!quiet} />}
        </div>
        <div>
          {first && <NothingPlanned />}
          {facts.chief && first && <Chief {...facts.chief} />}
        </div>
      </div>
      {done && (
        <div className="inbox-toast">
          <Toast
            action={en.inbox.undo}
            onAction={() => {
              void undo(done.id);
            }}
          >
            {en.inbox.sentence(done.short)}
          </Toast>
        </div>
      )}
    </Page>
  );
}

function Waiting(props: {
  inbox: Inbox;
  now: Date;
  onAnswer: (id: string, choice: Choice) => void;
}) {
  const { inbox, now, onAnswer } = props;
  const changes = useChanges();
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
  const [next] = inbox.open;
  if (!next) {
    return (
      <Section
        title={en.overview.waiting}
        note={en.overview.carryOn}
        action={openInbox(en.overview.seeAnswers)}
      >
        <Question answered={en.overview.nothingWaits(inbox.answeredToday.length)} />
      </Section>
    );
  }

  const change = changes.of(next.id);
  const given = change?.kind === 'answer' ? change : null;
  const [oldest = next.askedAt] = inbox.open
    .map(({ askedAt }) => askedAt)
    .sort((one, other) => Date.parse(one) - Date.parse(other));
  const day = dayName(oldest, now);
  const openNext = () => {
    void navigate({ to: '/inbox/$questionId', params: { questionId: next.id } });
  };
  return (
    <Section
      title={en.overview.waiting}
      note={en.overview.decisions(inbox.open.length, day === en.time.today ? timeOf(oldest) : day)}
      action={openInbox(en.overview.openInbox)}
    >
      {given?.failed && (
        <div className="inbox-lost">
          <Banner
            title={en.inbox.notSaved}
            tone="act"
            // A rule is made only where the box for it can be seen (R-05).
            action={given.always ? en.inbox.details : en.inbox.sendAgain}
            onAction={() => {
              if (given.always) openNext();
              else onAnswer(next.id, given.choice);
            }}
          >
            {given.failed.connection
              ? en.inbox.notSavedText(timeOf(given.failed.at))
              : en.inbox.stillHere}
          </Banner>
        </div>
      )}
      {given?.under ? (
        <Question answered={next[given.choice]} />
      ) : (
        <Question
          wide
          question={next.question}
          why={next.why}
          name={next.agent.name}
          role={next.agent.role}
          {...(next.agent.face !== null && { face: next.agent.face })}
          yes={next.yes}
          no={next.no}
          onYes={() => {
            onAnswer(next.id, 'yes');
          }}
          onNo={() => {
            onAnswer(next.id, 'no');
          }}
        />
      )}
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

/** Without "Ask Victoria", which needs a model (F16). */
function Chief({ name, role, face }: NonNullable<Facts['chief']>) {
  return (
    <Section title={en.overview.chief}>
      <div className="question-who">
        <Face name={name} size="md" {...(face !== null && { src: face })} />
        <div>
          <AgentName name={name} role={role} />
          <p className="ty-small inbox-soft">{en.overview.readyToPlan}</p>
        </div>
      </div>
    </Section>
  );
}
