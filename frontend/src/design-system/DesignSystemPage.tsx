import { useState } from 'react';

import { Button, Health, type MenuEntry, Question, Sidebar } from '../ui';
import maya from './maya.webp';

// The same content as the design system's own previews, so that the two can be compared.

const menu: MenuEntry[] = [
  { id: 'overview', icon: 'overview', label: 'Overview' },
  { id: 'map', icon: 'map', label: 'Map' },
  { id: 'inbox', icon: 'inbox', label: 'Inbox', count: 4 },
  { id: 'calendar', icon: 'calendar', label: 'Calendar' },
  { id: 'private', icon: 'private', label: 'Private', count: 5 },
  { id: 'ideas', icon: 'ideas', label: 'Ideas' },
  { id: 'lab', icon: 'lab', label: 'R&D' },
  { id: 'trading', icon: 'trading', label: 'Trading' },
  { id: 'money', icon: 'money', label: 'Finances' },
  { id: 'memory', icon: 'memory', label: 'Memory' },
  { id: 'world', icon: 'world', label: 'World map' },
];
const foot: MenuEntry[] = [
  { id: 'mode', icon: 'night', label: 'Night' },
  { id: 'settings', icon: 'settings', label: 'Settings' },
];

/** A page for developers, never part of the product: four components by day and by night. */
export function DesignSystemPage() {
  return (
    <>
      <Look name="day" />
      <Look name="night" />
    </>
  );
}

function Look({ name }: { name: 'day' | 'night' }) {
  const [answered, setAnswered] = useState('');
  const [current, setCurrent] = useState('overview');
  return (
    <section
      aria-label={name}
      className="go"
      data-theme={name === 'night' ? 'dark' : undefined}
      style={{ background: 'var(--panel)' }}
    >
      <div role="group" aria-label="Button" className="go-demo">
        <div style={{ display: 'grid', gap: 20 }}>
          <div className="go-acts">
            <Button variant="brand">Set the focus</Button>
            <Button>Not now</Button>
            <Button variant="turn">Raise it</Button>
            <Button variant="danger" icon="end-call">
              End call
            </Button>
            <Button variant="plain">Show all</Button>
          </div>
          <div className="go-acts">
            <Button variant="brand" icon="video">
              Join
            </Button>
            <Button size="sm">Undo</Button>
            <Button variant="brand" busy>
              Saving
            </Button>
            <Button disabled>Join</Button>
          </div>
        </div>
      </div>
      <div role="group" aria-label="Health" className="go-demo">
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: 12, alignItems: 'center' }}>
          <Health state="Good" />
          <Health state="Watch">costs more than it earns</Health>
          <Health state="Act">payments have stopped</Health>
        </div>
      </div>
      <div role="group" aria-label="Question" className="go-demo">
        <div style={{ maxWidth: 520, display: 'grid', gap: 28 }}>
          <Question
            name="Maya"
            role="Manager"
            face={maya}
            question="Raise the ad budget from €450 to €600?"
            why="The new text brings a customer for €24. At €600 we expect 6 more this month."
            yes="Raise it"
            no="Keep €450"
            answered={answered}
            onYes={() => {
              setAnswered('You raised the ad budget to €600.');
            }}
            onNo={() => {
              setAnswered('You kept the ad budget at €450.');
            }}
            onUndo={() => {
              setAnswered('');
            }}
          />
          <Question answered="You asked for €190 a month on Shift swap." onUndo={() => undefined} />
        </div>
      </div>
      <div role="group" aria-label="Sidebar" className="go-demo">
        <div
          style={{
            display: 'flex',
            gap: 24,
            height: 750,
            padding: 20,
            margin: -24,
            background: 'var(--air)',
          }}
        >
          <Sidebar items={menu} foot={foot} current={current} onGo={setCurrent} />
          <Sidebar items={menu} foot={foot} current={current} onGo={setCurrent} tight />
        </div>
      </div>
    </section>
  );
}
