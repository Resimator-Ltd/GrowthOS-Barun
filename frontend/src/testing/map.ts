import type { CityMap, MapBusiness } from '../api/map';

const business = (name: string, more: Partial<MapBusiness>): MapBusiness => ({
  // Everybody works, unless a test says otherwise.
  working: more.agents ?? 1,
  id: name.toLowerCase().replaceAll(' ', '-'),
  name,
  line: null,
  health: 'Good',
  stage: 'Growing',
  running: 'none',
  paused: false,
  agents: 1,
  teams: 1,
  questions: 0,
  ...more,
});

/** R2-Map-List, with some of its businesses. */
export const city: CityMap = {
  agents: 46,
  working: 46,
  businesses: 6,
  production: [
    business('Route day', {
      line: 'Plans the day for delivery drivers',
      health: 'Act',
      stage: 'Validating',
      agents: 2,
      questions: 1,
    }),
    business('Expense notes', {
      line: 'Receipts from a photo',
      stage: 'Designing',
      agents: 2,
    }),
  ],
  industries: [
    {
      id: 'finance',
      name: 'Finance tech',
      businesses: [
        business('Invoice check', {
          line: 'Finds mistakes in supplier invoices',
          running: 'fully',
          teams: 4,
          questions: 1,
        }),
        business('Late payments', { running: 'fully', teams: 4 }),
      ],
    },
    {
      id: 'food',
      name: 'Restaurant & hospitality tech',
      businesses: [business('Table notes', { health: 'Watch', stage: 'Launching' })],
    },
  ],
  others: [business('Quote maker', { health: null, running: 'partly', questions: 1 })],
  headquarters: { agents: 5, questions: 1, chief: { name: 'Victoria', role: 'Chief' } },
  decisions: [
    {
      id: 'price-data',
      question: 'Sign in to the price data again?',
      about: 'Trading, on paper',
      business: null,
    },
    {
      id: 'ad-budget',
      question: 'Raise the ad budget from €450 to €600?',
      about: 'Invoice check',
      business: 'invoice-check',
    },
    {
      id: 'late-orders',
      question: 'Start with "Late supplier orders"?',
      about: 'Idea factory',
      business: null,
    },
  ],
  now: [
    {
      name: 'Mei',
      role: 'Tester',
      title: 'Check old phones',
      business: { id: 'job-photos', name: 'Job photos' },
      since: '2026-12-25T10:14:00+02:00',
    },
    {
      name: 'Amina',
      role: 'Listener',
      title: 'Read the forums',
      business: null,
      since: '2026-12-25T10:12:00+02:00',
    },
  ],
};

/** R2-Industry-Plain: Clara and Oliver work in Finance tech, and Mei somewhere else. */
export const busyCity: CityMap = {
  ...city,
  now: [
    ...city.now,
    {
      name: 'Clara',
      role: 'Ads manager',
      title: 'Test a new headline',
      business: { id: 'invoice-check', name: 'Invoice check' },
      since: '2026-12-25T10:14:00+02:00',
    },
    {
      name: 'Oliver',
      role: 'Manager',
      title: 'Read the weekly numbers',
      business: { id: 'late-payments', name: 'Late payments' },
      since: '2026-12-25T10:12:00+02:00',
    },
    {
      name: 'Erik',
      role: 'Developer',
      title: 'Fix the PDF import',
      business: { id: 'invoice-check', name: 'Invoice check' },
      since: '2026-12-25T09:20:00+02:00',
    },
  ],
};

/** Before there is anything. */
export const emptyCity: CityMap = {
  agents: 0,
  working: 0,
  businesses: 0,
  production: [],
  industries: [],
  others: [],
  headquarters: { agents: 0, questions: 0, chief: null },
  decisions: [],
  now: [],
};
