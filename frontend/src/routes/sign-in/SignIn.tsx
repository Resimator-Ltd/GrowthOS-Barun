import { useNavigate } from '@tanstack/react-router';
import { type SyntheticEvent, useEffect, useRef, useState } from 'react';

import { ask, type Failure } from '../../api/ask';
import { api } from '../../api/client';
import { en } from '../../messages/en';
import { Button, Field } from '../../ui';
import { Card } from './Card';

type Step = 'ask' | 'sent' | 'open' | 'old-link';

/** Signing in with a link by email. `token` is the part of the link after the #, if there is one. */
export function SignIn({ token }: { token: string }) {
  const [step, setStep] = useState<Step>(token === '' ? 'ask' : 'open');
  const [replaced, setReplaced] = useState(false);

  function goTo(next: Step) {
    setStep(next);
    setReplaced(true);
  }

  switch (step) {
    case 'open':
      return (
        <OpenTheCity
          token={token}
          onOldLink={() => {
            goTo('old-link');
          }}
        />
      );
    case 'sent':
      return (
        <Card title={en.signIn.sentTitle} text={en.signIn.sentText} replaced={replaced}>
          <div className="sign-in-another">
            <a
              className="go-link"
              href="/sign-in"
              onClick={(event) => {
                event.preventDefault();
                goTo('ask');
              }}
            >
              {en.signIn.another}
            </a>
          </div>
        </Card>
      );
    case 'ask':
    case 'old-link': {
      const old = step === 'old-link';
      return (
        <Card
          title={old ? en.signIn.oldLinkTitle : en.signIn.title}
          text={old ? en.signIn.oldLinkText : en.signIn.intro}
          replaced={replaced}
        >
          <AskForLink
            onSent={() => {
              goTo('sent');
            }}
          />
          {!old && <p className="ty-small sign-in-footnote">{en.signIn.footnote}</p>}
        </Card>
      );
    }
  }
}

function AskForLink({ onSent }: { onSent: () => void }) {
  const [email, setEmail] = useState('');
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);

  async function send() {
    if (busy) return;
    setBusy(true);
    const { failure } = await ask(api.POST('/api/v1/auth/link', { body: { email } }));
    setBusy(false);
    if (failure === null) {
      onSent();
      return;
    }
    setError(wordsForLink(failure));
    form.current?.querySelector('input')?.focus();
  }

  return (
    <form
      ref={form}
      noValidate
      onSubmit={(event: SyntheticEvent) => {
        event.preventDefault();
        void send();
      }}
    >
      <div className="sign-in-field">
        <Field
          label={en.signIn.email}
          type="email"
          name="email"
          autoComplete="email"
          placeholder={en.signIn.emailExample}
          value={email}
          {...(error !== '' && { error })}
          onChange={(event: { target: HTMLInputElement }) => {
            setEmail(event.target.value);
            setError('');
          }}
        />
      </div>
      <div className="sign-in-button">
        <Button
          variant="brand"
          block
          busy={busy}
          onClick={() => {
            void send();
          }}
        >
          {en.signIn.send}
        </Button>
      </div>
    </form>
  );
}

function wordsForLink(failure: Failure): string {
  if (failure === 'not-an-email-address') return en.errors.notAnAddress;
  if (failure === 'too-many-tries') return en.errors.tooManyTries;
  return en.errors.linkNotSent;
}

/** Opening the link shows this. Only the button uses it, so a program that reads mail cannot (F20). */
function OpenTheCity({ token, onOldLink }: { token: string; onOldLink: () => void }) {
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const navigate = useNavigate();
  const button = useRef<HTMLDivElement>(null);

  // A button that waits is switched off, and the browser then takes the focus from it.
  useEffect(() => {
    if (error !== '') button.current?.querySelector('button')?.focus();
  }, [error]);

  async function open() {
    setBusy(true);
    setError('');
    const { failure } = await ask(api.POST('/api/v1/auth/session', { body: { token } }));
    if (failure === null) {
      // The link is used up, so it does not stay in the way back.
      await navigate({ to: '/overview', replace: true });
      return;
    }
    setBusy(false);
    if (failure === 'link-no-longer-works') {
      onOldLink();
      return;
    }
    setError(failure === 'too-many-tries' ? en.errors.tooManyTries : en.errors.connectionLost);
  }

  return (
    <Card title={en.signIn.title}>
      <div ref={button} className="sign-in-button">
        <Button
          variant="brand"
          block
          busy={busy}
          onClick={() => {
            void open();
          }}
        >
          {en.signIn.open}
        </Button>
      </div>
      {error !== '' && (
        <p role="alert" className="ty-small sign-in-error">
          {error}
        </p>
      )}
    </Card>
  );
}
