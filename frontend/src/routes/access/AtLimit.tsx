import { useNavigate } from '@tanstack/react-router';

import type { ModelProvider } from '../../api/access';
import { en } from '../../messages/en';
import { useNow } from '../../shell/page-parts';
import { nextMonth } from '../../shell/when';
import { Banner } from '../../ui';
import { amountOf, limitOf } from '../models/words';

/** Says which providers are at their limit or near it (R7-Access-Provider-Limit). */
export function AtLimit(props: {
  providers: ModelProvider[];
  onManage: (provider: ModelProvider) => void;
}) {
  const told = props.providers.filter(({ limit }) => limit !== null && limit.stands !== 'below');
  if (told.length === 0) return null;
  return (
    <div className="go-section access-limits">
      {told.map((one) => (
        <One key={one.id} one={one} onManage={props.onManage} />
      ))}
    </div>
  );
}

function One({ one, onManage }: { one: ModelProvider; onManage: (one: ModelProvider) => void }) {
  const { name, currency, limit } = one;
  const navigate = useNavigate();
  const now = useNow();
  if (!limit) return null;
  const used = en.access.usedOf(
    amountOf({ millionths: limit.millionths, currency }),
    limitOf(limit.cents, currency),
  );
  const manage = () => {
    onManage(one);
  };
  if (limit.stands === 'near') {
    return (
      <Banner
        title={en.access.nearLimit(name)}
        tone="watch"
        action={en.access.changeLimit}
        onAction={manage}
      >
        {en.access.nearLimitText(used)}
      </Banner>
    );
  }
  const { question, withBackup, withoutBackup } = limit;
  // An agent asked, so the answer is given in the inbox and only there. Without a question the owner has said
  // no, or no agent has needed more yet, and nothing waits for an answer (R-35).
  const answer = () => {
    if (question === null) manage();
    else void navigate({ to: '/inbox/$questionId', params: { questionId: question } });
  };
  return (
    <Banner
      title={en.access.atLimit(name)}
      tone={question === null ? 'watch' : 'act'}
      action={en.access.raise}
      onAction={answer}
    >
      {en.access.atLimitText(used, withBackup, withoutBackup, nextMonth(now))}
    </Banner>
  );
}
