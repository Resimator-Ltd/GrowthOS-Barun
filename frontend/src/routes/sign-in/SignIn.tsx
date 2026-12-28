import { useNavigate } from '@tanstack/react-router';
import { type ReactNode, type SyntheticEvent, useRef, useState } from 'react';

import { ask, type Failure } from '../../api/ask';
import { api } from '../../api/client';
import { en } from '../../messages/en';
import { Button, Field, Wordmark } from '../../ui';
import city from './city.jpg';
import './sign-in.css';

type Step = 'ask' | 'sent' | 'open' | 'old-link';

/** Signing in with a link by email. `token` is the part of the link after the #, if there is one. */
export function SignIn({ token }: { token: string }) {
  const [step, setStep] = useState<Step>(token === '' ? 'ask' : 'open');
  switch (step) {
    case 'open':
      return (
        <OpenTheCity
          token={token}
          onOldLink={() => {
            setStep('old-link');
          }}
        />
      );
    case 'sent':
      return (
        <Card title={en.signIn.sentTitle} text={en.signIn.sentText}>
          <div className="sign-in-another">
            <a
              className="go-link"
              href="/sign-in"
              onClick={(event) => {
                event.preventDefault();
                setStep('ask');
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
        >
          <AskForLink
            onSent={() => {
              setStep('sent');
            }}
          />
          {!old && <p className="ty-small sign-in-footnote">{en.signIn.footnote}</p>}
        </Card>
      );
    }
  }
}

function Card({ title, text, children }: { title: string; text?: string; children: ReactNode }) {
  return (
    <div className="go sign-in">
      <img className="sign-in-city" src={city} alt="" />
      <main className="go-panel">
        <div className="go-section">
          <Wordmark size={20} symbol />
          <h1 className="ty-title-lg">{title}</h1>
          {text !== undefined && <p className="ty-ui sign-in-text">{text}</p>}
          {children}
        </div>
      </main>
    </div>
  );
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

  async function open() {
    setBusy(true);
    setError('');
    const { failure } = await ask(api.POST('/api/v1/auth/session', { body: { token } }));
    if (failure === null) {
      // The link is used up, so it does not stay in the way back.
      await navigate({ to: '/', replace: true });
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
      <div className="sign-in-button">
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
