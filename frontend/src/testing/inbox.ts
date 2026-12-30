import type { AnsweredQuestion, Inbox, OpenQuestion, WholeQuestion } from '../api/questions';

/** Friday 25 December, 10:15 in Helsinki: the moment of the frames. */
export const now = new Date('2026-12-25T10:15:00+02:00');

const trading = { business: null, name: 'Trading', note: 'Paper money', health: 'Act' } as const;
const shiftSwap = {
  business: 'shift-swap',
  name: 'Shift swap',
  note: 'In production',
  health: 'Good',
} as const;
const invoiceCheck = {
  business: 'invoice-check',
  name: 'Invoice check',
  note: 'Finance tech',
  health: 'Good',
} as const;
const ideaFactory = {
  business: null,
  name: 'Idea factory',
  note: 'Pains and ideas',
  health: 'Good',
} as const;

const open: OpenQuestion[] = [
  {
    id: 'price-data',
    filter: 'access',
    about: trading,
    agent: { name: 'Diego', role: 'Data', face: null },
    question: 'Sign in to the price data again?',
    why: 'The sign-in expired at 14:10 yesterday. Open trades keep their stops.',
    yes: 'Sign in',
    no: 'Pause trading',
    askedAt: '2026-12-24T14:12:00+02:00',
    expiresAt: null,
    ifNoAnswer: 'no new trades start. Open ones keep their stops.',
  },
  {
    id: 'price',
    filter: 'money',
    about: shiftSwap,
    agent: { name: 'John', role: 'Manager', face: null },
    question: 'Ask buyers for €190 a month?',
    why: 'I suggest yes. They lose about six hours a month on this today.',
    yes: 'Use €190',
    no: 'Change price',
    askedAt: '2026-12-24T16:05:00+02:00',
    expiresAt: null,
    ifNoAnswer: 'John keeps talking to buyers without a price.',
  },
  {
    id: 'ad-budget',
    filter: 'money',
    about: invoiceCheck,
    agent: { name: 'Clara', role: 'Ads manager', face: null },
    question: 'Raise the ad budget from €450 to €600?',
    why: 'I suggest yes. Search ads brought 4 of the last 6 customers, at about €112 each.',
    yes: 'Raise to €600',
    no: 'Keep €450',
    askedAt: '2026-12-25T08:40:00+02:00',
    expiresAt: '2026-12-25T12:00:00+02:00',
    ifNoAnswer: 'Clara keeps €450 and asks again on Monday.',
  },
  {
    id: 'late-orders',
    filter: 'start',
    about: ideaFactory,
    agent: { name: 'Karin', role: 'Judge', face: null },
    question: 'Start with "Late supplier orders"?',
    why: 'The best of 31 pains today. Nine people described it this week.',
    yes: 'Start it',
    no: 'Not now',
    askedAt: '2026-12-25T09:10:00+02:00',
    expiresAt: '2026-12-28T09:00:00+02:00',
    ifNoAnswer: 'the idea stays scored and nothing starts.',
  },
];

/** R1-Inbox. The answers are younger than in the frame, so that they can still be undone (F22). */
export const inbox: Inbox = {
  open,
  expired: [],
  answeredToday: [
    {
      id: 'store-text',
      about: { business: 'table-notes', name: 'Table notes', note: 'Growing', health: 'Good' },
      short: 'Approved the store text',
      text: 'The store text is approved.',
      answeredAt: '2026-12-25T10:12:00+02:00',
      undoUntil: '2026-12-25T10:22:00+02:00',
    },
    {
      id: 'ad-account',
      about: { business: 'quote-maker', name: 'Quote maker', note: 'Growing', health: 'Good' },
      short: 'Said no to a second ad account',
      text: 'There is no second ad account.',
      answeredAt: '2026-12-25T09:10:00+02:00',
      undoUntil: '2026-12-25T09:20:00+02:00',
    },
  ],
  rules: 6,
};

/** R1-Inbox-Expired. */
export const expired = {
  id: 'pdf-fix',
  about: invoiceCheck,
  expiredAt: '2026-12-24T18:00:00+02:00',
  text: 'Erik (Developer) asked: "Ship the PDF fix without a second test?" He did what he said he would with no answer: he ran the second test and shipped this morning.',
};

const at = { answeredAt: '2026-12-25T10:15:00+02:00', undoUntil: '2026-12-25T10:25:00+02:00' };

/** What the server says to each answer: R1-Inbox-Answered, R1-Inbox-Kept, R1-Inbox-AnsweredPrice. */
export const answers: Record<string, AnsweredQuestion> = {
  'ad-budget yes': {
    id: 'ad-budget',
    about: invoiceCheck,
    short: 'Ad budget raised to €600',
    text: 'Ad budget raised to €600. Clara starts at 11:00.',
    ...at,
  },
  'ad-budget no': {
    id: 'ad-budget',
    about: invoiceCheck,
    short: 'Ad budget stays at €450',
    text: 'The ad budget stays at €450. Clara asks again on Monday.',
    ...at,
  },
  'price-data no': {
    id: 'price-data',
    about: trading,
    short: 'Trading is paused',
    text: 'Trading is paused. Open trades keep their stops.',
    ...at,
  },
  'price yes': {
    id: 'price',
    about: shiftSwap,
    short: 'Shift swap asks €190 a month',
    text: 'Buyers are asked for €190 a month. John tells the two who are waiting today.',
    ...at,
  },
};

/** R1-Question and R1-Question-Next. */
export const whole: Record<string, WholeQuestion> = {
  'ad-budget': {
    id: 'ad-budget',
    about: invoiceCheck,
    agent: { name: 'Clara', role: 'Ads manager', face: null },
    question: 'Raise the ad budget from €450 to €600?',
    recommendation: 'Raise search ads from €450 to €600 a month, starting today.',
    yes: 'Raise to €600',
    no: 'Keep €450',
    why: 'Search ads brought 4 of the last 6 customers, at about €112 each. Social ads brought none in 30 days.',
    cost: "€150 more a month, from Invoice check's own profit of €2,130. The ad budget is then at 82% of its limit.",
    ifNoAnswer: 'Clara keeps €450 and asks again on Monday.',
    askedAt: '2026-12-25T08:40:00+02:00',
    expiresAt: '2026-12-25T12:00:00+02:00',
    proof: [
      { label: 'Google Ads', url: 'https://ads.example/1', updatedAt: '2026-12-25T09:40:00+02:00' },
      { label: 'Stripe', url: 'https://pay.example/1', updatedAt: '2026-12-25T09:55:00+02:00' },
    ],
    plan: [
      { text: 'Move €150 to search ads', who: 'Clara', state: 'next' },
      { text: 'Pause the two weakest social ads', who: 'Clara', state: 'next' },
      { text: 'Report customers and cost', who: 'Clara, Friday 1 January', state: 'next' },
    ],
    lastTime:
      'On 3 December you raised it from €300 to €450. It brought 3 customers in three weeks.',
    always: 'Let Clara move up to €150 a month between ad channels without asking.',
    answered: null,
    expired: null,
  },
  price: {
    id: 'price',
    about: shiftSwap,
    agent: { name: 'John', role: 'Manager', face: null },
    question: 'Ask buyers for €190 a month?',
    recommendation: 'Quote €190 a month to the next five buyers.',
    yes: 'Use €190',
    no: 'Change price',
    why: 'Buyers lose about six hours a month on this today. At their wages that is about €240.',
    cost: 'Nothing to try. A price that is too high costs talks, not money.',
    ifNoAnswer: 'John keeps talking to buyers without a price.',
    askedAt: '2026-12-24T16:05:00+02:00',
    expiresAt: null,
    proof: [],
    plan: [
      { text: 'Quote €190 to five buyers', who: 'John', state: 'next' },
      {
        text: 'Report who said yes and why not',
        who: 'John, Wednesday 30 December',
        state: 'next',
      },
    ],
    lastTime: null,
    always: null,
    answered: null,
    expired: null,
  },
};
