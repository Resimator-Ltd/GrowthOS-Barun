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
import { amountsOf, inFront, kindOf } from '../models/words';
import { ModelDialog } from './ModelDialog';

/** What was changed, and which choice Undo takes back. */
interface Changed {
  text: string;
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
  const [notDone, setNotDone] = useState<{ title: string; text: string } | null>(null);
  const rows = useRef<HTMLDivElement>(null);
  useFocusAfterFailure(failed);

  function begin() {
    setChanged(null);
    setNotDone(null);
  }

  /** Gives why nothing was changed, which the dialog says. */
  async function onUse(work: KindOfWork, model: string, backup: string): Promise<string | null> {
    begin();
    const made = (after: AgentModels | undefined) => {
      const is = after?.work.find((one) => one.kind === work.kind);
      return is?.model === model && is.backup === backup ? is.choice : null;
    };
    const why = await tell(changeModels(id, work, model, backup), (after) => made(after) !== null);
    // An earlier press may have done it without an answer. Then this one finds another choice, and it is
    // the one that the owner wants.
    const choice = made(queries.getQueryData(query.queryKey));
    if (why && !(why.failure === 'models-changed' && choice !== null))
      return why.certain ? en.models.notChanged(why.text) : en.models.maybeNot(why.text);
    setAsking(null);
    if (choice === null) setNotDone({ title: en.models.meanwhile, text: '' });
    else {
      const isBackup = model === work.model;
      const chosen = nameOf(work, isBackup ? backup : model);
      const says = isBackup ? en.models.hasBackup : en.models.uses;
      setChanged({ text: says(name, chosen, kindOf(work.kind)), choice });
    }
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
      setNotDone({ title, text: why.text });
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
      {notDone && (
        <Banner title={notDone.title} tone="act">
          {notDone.text}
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
                title={inFront(kindOf(work.kind))}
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
            action={en.inbox.undo}
            onAction={() => {
              void onUndo(changed);
            }}
          >
            {changed.text}
          </Toast>
        </div>
      )}
    </Section>
  );
}

function nameOf({ options }: KindOfWork, id: string): string {
  return options.find((one) => one.id === id)?.name ?? en.models.gone;
}
