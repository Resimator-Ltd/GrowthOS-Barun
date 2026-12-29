import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useRef, useState } from 'react';

import {
  type AgentModels,
  agentModelsQuery,
  changeModels,
  type KindOfWork,
  undoModels,
} from '../../api/models';
import { useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { ASK_EVERY } from '../../shell/connection';
import { goOnAt, useFocusAfterFailure, useToast } from '../../shell/page-parts';
import { Banner, ListRow, Section, Skeleton, Toast } from '../../ui';
import { amountsOf, inFront } from '../models/words';
import { ModelDialog } from './ModelDialog';

/** What was changed, and which choice Undo takes back. */
interface Changed {
  model: string;
  kind: string;
  choice: string;
}

/** Which model does which work of this agent (R2-Agent, R2-Agent-Model). */
export function ModelsOf({ id, name }: { id: string; name: string }) {
  const query = agentModelsQuery(id);
  const queries = useQueryClient();
  const { data, errorUpdateCount, refetch } = useQuery({ ...query, refetchInterval: ASK_EVERY });
  const failed = data === undefined && errorUpdateCount > 0;
  const { busy, tell } = useTell<AgentModels>(query.queryKey);
  const [asking, setAsking] = useState<KindOfWork | null>(null);
  const [changed, setChanged] = useToast<Changed>();
  const [notUndone, setNotUndone] = useState<{ title: string; text: string } | null>(null);
  const rows = useRef<HTMLDivElement>(null);
  useFocusAfterFailure(failed);

  function begin() {
    setChanged(null);
    setNotUndone(null);
  }

  /** Gives why nothing was changed, which the dialog says. */
  async function onUse(work: KindOfWork, model: string, backup: string): Promise<string | null> {
    begin();
    const isThere = (after: AgentModels) => {
      const made = after.work.find((one) => one.kind === work.kind);
      return made?.model === model && made.backup === backup;
    };
    const why = await tell(changeModels(id, work, model, backup), isThere);
    if (why) return why.certain ? en.models.notChanged(why.text) : en.models.maybeNot(why.text);
    setAsking(null);
    const chosen = work.options.find((one) => one.id === model)?.name ?? '';
    // Also when the answer was lost and the page asked again.
    const after = queries.getQueryData<AgentModels>(query.queryKey);
    const made = after?.work.find((one) => one.kind === work.kind);
    setChanged({ model: chosen, kind: work.kind, choice: made?.choice ?? '' });
    return null;
  }

  async function onUndo({ choice }: Changed) {
    begin();
    const why = await tell(undoModels(id, choice), (after) =>
      after.work.every((one) => one.choice !== choice),
    );
    goOnAt(rows.current);
    if (why) {
      const title = why.certain ? en.models.notUndone : en.models.maybeNotUndone;
      setNotUndone({ title, text: why.text });
    }
  }

  return (
    <Section title={en.pages.models} note={en.models.oneForEach}>
      {!data && !failed && <Skeleton rows={2} />}
      {failed && (
        <Banner
          title={en.models.notLoaded}
          tone="offline"
          action={en.errors.tryAgain}
          onAction={() => {
            void refetch();
          }}
        />
      )}
      {notUndone && (
        <Banner title={notUndone.title} tone="act">
          {notUndone.text}
        </Banner>
      )}
      {data && (
        <div ref={rows} tabIndex={-1} className="agent-main">
          {data.work.length === 0 && (
            <p className="ty-small inbox-soft">{en.models.noneSet(name)}</p>
          )}
          {data.work.map((work) => (
            <div key={work.kind} className="agent-task">
              <ListRow
                title={inFront(work.kind)}
                note={en.models.pair(nameOf(work, work.model), nameOf(work, work.backup))}
                onClick={() => {
                  begin();
                  setAsking(work);
                }}
              />
            </div>
          ))}
          {data.work.length > 0 && (
            <p className="ty-small inbox-soft models-sum">
              {en.models.thisMonth(amountsOf(data.cost))}
            </p>
          )}
        </div>
      )}
      <p className="agent-link">
        <Link className="go-link" to="/agents/models">
          {en.models.forEvery}
        </Link>
      </p>
      {asking && (
        <ModelDialog
          name={name}
          work={asking}
          busy={busy}
          onUse={onUse}
          onClose={() => {
            setAsking(null);
          }}
        />
      )}
      {changed && (
        <div className="inbox-toast">
          <Toast
            {...(changed.choice !== '' && {
              action: en.inbox.undo,
              onAction: () => {
                void onUndo(changed);
              },
            })}
          >
            {en.models.uses(name, changed.model, changed.kind)}
          </Toast>
        </div>
      )}
    </Section>
  );
}

function nameOf({ options }: KindOfWork, id: string): string {
  return options.find((one) => one.id === id)?.name ?? en.models.gone;
}
