import { useQuery, useQueryClient } from '@tanstack/react-query';
import { type ChangeEvent, useRef, useState } from 'react';

import {
  bothAreRight,
  correct,
  isRight,
  type MemoryKind,
  type MemoryPage,
  memoryQuery,
  type OneMemory,
  remove,
  restore,
} from '../../api/memory';
import { type NotDone, useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { Page } from '../../shell/Page';
import {
  goOnAt,
  oldNews,
  type OldNews,
  useFocusAfterFailure,
  useNow,
  useToast,
} from '../../shell/page-parts';
import { sinceDay, timeOf } from '../../shell/when';
import {
  Banner,
  Button,
  EmptyState,
  Icon,
  Link,
  SearchField,
  Section,
  Skeleton,
  Tabs,
  Tag,
  Toast,
} from '../../ui';
import '../inbox/inbox.css';
import { KeyMenu } from '../agent/KeyMenu';
import { Correct } from './Correct';
import { Delete } from './Delete';
import './memory.css';
import { find, kinds, sourceOf, usedBy } from './words';

/** What the company knows (R7-Memory). Adding a note and what agents use most come later. */
export function Memory() {
  const known = useQuery({ ...memoryQuery, refetchInterval: ASK_EVERY });
  const { data, errorUpdateCount, refetch } = known;
  // The library forgets the error while it asks again. The page goes on saying what it said.
  const failed = data === undefined && errorUpdateCount > 0;
  useFocusAfterFailure(failed);

  if (data) return <Loaded page={data} old={oldNews(known)} />;
  return (
    <Page
      title={en.menu.memory}
      note={en.memory.note}
      {...(failed ? { ownProblem: true } : { busy: true })}
    >
      <Section>
        {failed ? (
          <Banner
            title={en.errors.connectionLost}
            tone="offline"
            action={en.errors.tryAgain}
            onAction={() => {
              void refetch();
            }}
          />
        ) : (
          <Skeleton rows={6} />
        )}
      </Section>
    </Page>
  );
}

/** What the owner is asked about one memory. */
interface Asking {
  what: 'correct' | 'delete';
  one: OneMemory;
}

/** What was not done. `still` is one that should be gone. Once it is, this is not true any more. */
interface Failure {
  title: string;
  text: string;
  still?: string | undefined;
}

/** What was done, and which one Undo brings back. */
interface Done {
  text: string;
  back?: string;
}

function Loaded({ page, old }: { page: MemoryPage; old: OldNews }) {
  const { all, conflicts, deleted } = page;
  const now = useNow();
  const queries = useQueryClient();
  const { busy, tell } = useTell<MemoryPage>(memoryQuery.queryKey);
  const [letters, setLetters] = useState('');
  const [kind, setKind] = useState<MemoryKind | 'all'>('all');
  const [asking, setAsking] = useState<Asking | null>(null);
  const [notDone, setNotDone] = useState<Failure | null>(null);
  const [done, setDone] = useToast<Done>();
  const search = useRef<HTMLDivElement>(null);
  const has = (id: string) => (after: MemoryPage) => after.all.some((one) => one.id === id);

  function begin() {
    setNotDone(null);
    setDone(null);
  }

  /** `titles` are for what was certainly not done and for what nobody knows. */
  function report(why: NotDone, [not, maybe]: [string, string], still?: string) {
    if (why.failure === 'not-found') setNotDone({ title: en.memory.gone, text: '' });
    else setNotDone({ title: why.certain ? not : maybe, text: why.text, still });
  }

  /** Whether the last page that came still has a question about one of these. */
  const isAsked = (...ids: string[]) =>
    queries
      .getQueryData<MemoryPage>(memoryQuery.queryKey)
      ?.conflicts.some((pair) => ids.some((id) => pair.includes(id))) === true;

  /** Gives what is wrong, while what was written stays in the dialog. */
  async function onCorrect(one: OneMemory, text: string): Promise<string | null> {
    begin();
    const why = await tell(correct(one.id, text), (after) =>
      after.all.some(({ id, text: is }) => id === one.id && is === text.trim()),
    );
    if (why && why.failure !== 'not-found') {
      if (why.failure === 'unreadable-request') return en.memory.sayWhat;
      return why.certain ? en.memory.notSaved(why.text) : en.memory.maybeNotSaved(why.text);
    }
    setAsking(null);
    if (why) {
      report(why, ['', '']);
      goOnAt(null);
    } else setDone({ text: isAsked(one.id) ? en.memory.savedAsked : en.memory.saved });
    return null;
  }

  async function onDelete({ id, isRule }: OneMemory) {
    begin();
    const why = await tell(remove(id), (after) => !has(id)(after));
    setAsking(null);
    goOnAt(null);
    if (isRule) {
      // Undo would not make it a rule again, so it is not offered.
      if (why) report(why, [en.memory.ruleCounts, en.memory.ruleMayCount], id);
      else setDone({ text: en.memory.ruleEnded });
    } else if (why) report(why, [en.memory.notDeleted, en.memory.maybeNotDeleted], id);
    else setDone({ text: en.memory.deleted, back: id });
  }

  /** `pair` is what the owner looked at, the right one first. */
  async function onRight(pair: [string, string]) {
    begin();
    const [id, other] = pair;
    const why = await tell(
      isRight(id, other),
      (after) => has(id)(after) && after.deleted.some((one) => one.id === other),
    );
    goOnAt(null);
    if (why) report(why, [en.memory.notSettled, en.memory.maybeNotSettled]);
    else {
      const text = isAsked(id) ? en.memory.oneIsRightAsked : en.memory.oneIsRight;
      setDone({ text, back: other });
    }
  }

  async function onBoth(one: string, other: string) {
    begin();
    const why = await tell(
      bothAreRight(one, other),
      (after) =>
        has(one)(after) &&
        has(other)(after) &&
        !after.conflicts.some((pair) => pair.includes(one) && pair.includes(other)),
    );
    goOnAt(null);
    if (why) report(why, [en.memory.notSettled, en.memory.maybeNotSettled]);
    else setDone({ text: isAsked(one, other) ? en.memory.bothRightAsked : en.memory.bothRight });
  }

  async function onBack(id: string) {
    begin();
    const why = await tell(restore(id), has(id));
    if (why) report(why, [en.memory.notBack, en.memory.maybeNotBack]);
    goOnAt(null);
  }

  const isEmpty = all.length === 0 && deleted.length === 0;
  const wanted = letters.trim();
  const found = find(all, letters);
  const shown = kind === 'all' ? found : found.filter((one) => one.kind === kind);
  const title = wanted === '' ? en.memory.latest : en.memory.results;
  const clear = () => {
    setLetters('');
    // This button goes, so the keyboard goes on in the field.
    search.current?.querySelector('input')?.focus();
  };
  return (
    <Page title={en.menu.memory} note={en.memory.note} old={old}>
      {notDone && (notDone.still === undefined || has(notDone.still)(page)) && (
        <Section>
          <Banner title={notDone.title} tone="act">
            {notDone.text}
          </Banner>
        </Section>
      )}
      {isEmpty ? (
        <Section>
          <EmptyState title={en.memory.empty} icon="memory">
            {en.memory.emptyText}
          </EmptyState>
        </Section>
      ) : (
        <>
          <Section>
            <div className="memory-find">
              <div ref={search} className="memory-search">
                <SearchField
                  label={en.memory.search}
                  placeholder={en.memory.search}
                  value={letters}
                  onChange={(event: ChangeEvent<HTMLInputElement>) => {
                    setLetters(event.target.value);
                  }}
                />
              </div>
              <Tabs
                label={en.memory.kind}
                value={kind}
                items={(['all', ...kinds] as const).map((one) => ({
                  value: one,
                  label: en.memory.kinds[one](
                    one === 'all' ? all.length : all.filter((has) => has.kind === one).length,
                  ),
                }))}
                onChange={(value: string) => {
                  setKind(kinds.find((one) => one === value) ?? 'all');
                }}
              />
            </div>
          </Section>
          <div className="go-withside memory">
            <div>
              {conflicts.map((pair) => {
                const [one, other] = pair.map((id) => all.find((has) => has.id === id));
                return (
                  one &&
                  other && (
                    <Section
                      key={pair.join()}
                      title={en.memory.disagree}
                      note={en.memory.disagreeText}
                    >
                      <div className="memory-pair">
                        {[one, other].map((fact) => (
                          <div key={fact.id} className="memory-fact">
                            <p className="ty-ui-strong">{fact.text}</p>
                            <p className="ty-small inbox-soft">{sourceOf(fact, now)}</p>
                            <Button
                              variant="turn"
                              size="sm"
                              disabled={busy}
                              aria-label={en.memory.rightIs(fact.text)}
                              onClick={() => {
                                void onRight(
                                  fact.id === one.id ? [one.id, other.id] : [other.id, one.id],
                                );
                              }}
                            >
                              {en.memory.right}
                            </Button>
                          </div>
                        ))}
                      </div>
                      <Button
                        disabled={busy}
                        onClick={() => {
                          void onBoth(one.id, other.id);
                        }}
                      >
                        {en.memory.both}
                      </Button>
                    </Section>
                  )
                );
              })}
              <Section
                title={title}
                note={wanted === '' ? en.memory.latestText : en.memory.found(shown.length, wanted)}
              >
                {/* Whoever types does not see how the list changes, but hears it. */}
                <p role="status" className="inbox-unseen">
                  {wanted !== '' && en.memory.found(shown.length, wanted)}
                </p>
                {wanted !== '' && found.length === 0 && (
                  <EmptyState
                    title={en.memory.nothingFound(wanted)}
                    icon="search"
                    action={en.map.clear}
                    onAction={clear}
                  >
                    {en.map.nothingFoundText}
                  </EmptyState>
                )}
                {found.length > 0 && shown.length === 0 && wanted !== '' && (
                  <p className="ty-small inbox-soft">{en.memory.otherKind(found.length)}</p>
                )}
                {wanted === '' && shown.length === 0 && (
                  <p className="ty-small inbox-soft">
                    {all.length === 0 ? en.memory.noneLeft : en.memory.noneOfKind}
                  </p>
                )}
                {shown.length > 0 && (
                  <ul aria-label={title} className="memory-rows">
                    {shown.map((one) => (
                      <Row
                        key={one.id}
                        one={one}
                        now={now}
                        onAsk={(what) => {
                          begin();
                          setAsking({ what, one });
                        }}
                      />
                    ))}
                  </ul>
                )}
              </Section>
              {deleted.length > 0 && (
                <Section title={en.memory.deletedTitle} note={en.memory.deletedText}>
                  <ul aria-label={en.memory.deletedTitle} className="memory-rows">
                    {deleted.map(({ id, text, undoUntil }) => (
                      <li key={id} className="memory-row">
                        <div>
                          <p className="ty-ui-strong">{text}</p>
                          <p className="ty-small inbox-soft">
                            {en.memory.until(sinceDay(undoUntil, now), timeOf(undoUntil))}
                          </p>
                        </div>
                        <Button
                          size="sm"
                          disabled={busy}
                          aria-label={en.memory.bringBackThis(text)}
                          onClick={() => {
                            void onBack(id);
                          }}
                        >
                          {en.memory.bringBack}
                        </Button>
                      </li>
                    ))}
                  </ul>
                </Section>
              )}
            </div>
            <div>
              <Section title={en.memory.private}>
                <p className="ty-small inbox-soft">{en.memory.privateText}</p>
              </Section>
            </div>
          </div>
        </>
      )}
      {asking?.what === 'correct' && (
        <Correct
          text={asking.one.text}
          busy={busy}
          onSave={(text) => onCorrect(asking.one, text)}
          onClose={() => {
            setAsking(null);
          }}
        />
      )}
      {asking?.what === 'delete' && (
        <Delete
          one={asking.one}
          busy={busy}
          onDelete={() => {
            void onDelete(asking.one);
          }}
          onClose={() => {
            setAsking(null);
          }}
        />
      )}
      {done && (
        <div className="inbox-toast">
          <Toast
            {...(done.back !== undefined && {
              action: en.inbox.undo,
              onAction: () => {
                void onBack(done.back ?? '');
              },
            })}
          >
            {done.text}
          </Toast>
        </div>
      )}
    </Page>
  );
}

function Row(props: { one: OneMemory; now: Date; onAsk: (what: Asking['what']) => void }) {
  const { one, now, onAsk } = props;
  const { text, kind, source, isRule } = one;
  const from = sourceOf(one, now);
  return (
    <li className="memory-row">
      <div>
        <p className="ty-ui-strong">{text}</p>
        <div className="memory-source">
          <Icon name="link" size={16} />
          <p className="ty-small inbox-soft">
            {source.url === null ? from : <Link href={source.url}>{from}</Link>}
          </p>
        </div>
        <p className="ty-small inbox-soft">{usedBy(one.usedBy)}</p>
      </div>
      <Tag>{en.memory.one[kind]}</Tag>
      <KeyMenu
        label={en.memory.more(text)}
        items={[
          // Other words would allow something else, and that needs a new yes (F33).
          ...(isRule
            ? []
            : [
                {
                  label: en.memory.correct,
                  icon: 'edit' as const,
                  onClick: () => {
                    onAsk('correct');
                  },
                },
              ]),
          {
            label: en.memory.deleteIt,
            icon: 'delete',
            danger: true,
            onClick: () => {
              onAsk('delete');
            },
          },
        ]}
      />
    </li>
  );
}
