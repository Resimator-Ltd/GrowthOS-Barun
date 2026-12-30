import { type RefObject, useEffect, useState } from 'react';

import { type BusinessPlan, planQuery, setFocus, undoFocus } from '../../api/business';
import { type NotDone, useTell } from '../../api/tell';
import { en } from '../../messages/en';
import { goOnAt, useNow, useToast } from '../../shell/page-parts';
import { Banner, Question, Section, Toast } from '../../ui';
import { Lost, type NotSent } from '../ask/talk';

/** Sets what a business puts first. It lives as long as the page of the business, so that words that were not
 * set are still there after a look at another tab. */
export function useFocus(id: string) {
  const { busy, tell } = useTell<BusinessPlan>(planQuery(id).queryKey);
  const [notSet, setNotSet] = useState<NotSent | null>(null);
  const [notUndone, setNotUndone] = useState<(NotDone & { focus: string }) | null>(null);
  const [said, setSaid] = useToast<string>();

  async function put(text: string) {
    // An undo is under way. The field is empty by now, so the words stand beside it.
    if (busy) {
      setNotSet({ text, certain: true });
      return;
    }
    // Another focus takes the place of the one before, also of one that was not set.
    setNotSet(null);
    setNotUndone(null);
    setSaid(null);
    const why = await tell(setFocus(id, text), (after) => after.now.focus?.text === text);
    if (why) setNotSet({ text, certain: why.certain });
    else setSaid(text);
  }
  async function takeBack(focus: string) {
    setSaid(null);
    setNotUndone(null);
    const why = await tell(undoFocus(id, focus), (after) => after.now.focus?.id !== focus);
    if (why) setNotUndone({ ...why, focus });
  }
  return {
    busy,
    notSet,
    notUndone,
    said,
    put: (text: string) => {
      void put(text);
    },
    arrived: () => {
      setNotSet(null);
    },
    takeBack: (focus: string) => {
      void takeBack(focus);
    },
  };
}

type Setting = ReturnType<typeof useFocus>;

/** The words that were not set stand at the field. */
export function FocusLost(props: {
  setting: Setting;
  field: RefObject<HTMLDivElement | null>;
  /** The words that count now. */
  focus: string | null;
}) {
  const { setting, field, focus } = props;
  const { notSet, put, arrived } = setting;
  // It may have arrived all the same, and then it counts. That stays so when it is taken back later.
  const hasArrived = notSet?.certain === false && focus === notSet.text;
  useEffect(() => {
    if (hasArrived) arrived();
  });
  if (!notSet || focus === notSet.text) return null;
  return (
    <Lost
      notSent={notSet}
      titles={[en.business.focusNotSet, en.business.focusMaybeNotSet]}
      onAgain={() => {
        field.current?.querySelector('input')?.focus();
        put(notSet.text);
      }}
    />
  );
}

/** A new focus, for as long as it can be taken back (R2-Biz-FocusSet-Plain). */
export function NewFocus(props: {
  plan: BusinessPlan;
  setting: Setting;
  side: RefObject<HTMLDivElement | null>;
}) {
  const { plan, setting, side } = props;
  const { focus } = plan.now;
  const { notUndone, said } = setting;
  const time = useNow();
  if (!focus) return null;
  const canUndo = new Date(focus.undoUntil) > time;
  const undo = () => {
    goOnAt(side.current);
    setting.takeBack(focus.id);
  };
  return (
    <>
      {notUndone?.focus === focus.id && (
        <Section>
          <Banner
            title={notUndone.certain ? en.business.focusNotUndone : en.business.focusMaybeNotUndone}
            tone="act"
            {...(canUndo && { action: en.errors.tryAgain, onAction: undo })}
          >
            {notUndone.text}
          </Banner>
        </Section>
      )}
      {canUndo && (
        <Section>
          <Question answered={en.business.newFocus(focus.text)} onUndo={undo} />
        </Section>
      )}
      {canUndo && said === focus.text && (
        <div className="inbox-toast">
          <Toast action={en.inbox.undo} onAction={undo}>
            {en.business.focusSet(plan.name)}
          </Toast>
        </div>
      )}
    </>
  );
}
