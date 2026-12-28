import { expect, test } from 'vitest';

import example from '../../../seed/example.json';
import brief from '../../../docs/product/design-brief.md?raw';

const euro = (cents: number) => `€${(cents / 100).toLocaleString('en-GB')}`;
const sum = (numbers: number[]) => numbers.reduce((all, one) => all + one, 0);

test('the example data is what the brief says', () => {
  expect(example.businesses).toHaveLength(11);
  for (const { name, inCents, customers, costsCents } of example.businesses) {
    expect(brief).toContain(name);
    if (inCents)
      expect(brief).toContain(`${euro(inCents)} a month, ${String(customers)} customers`);
    if (costsCents) expect(brief).toContain(`${euro(costsCents)} a month`);
  }
  for (const cents of Object.values(example.month)) expect(brief).toContain(euro(cents));
  expect(brief).toContain(
    `${String(example.agents.working)}, of them ${String(example.agents.inLiveBusinesses)} in live businesses`,
  );
  expect(example.questions).toHaveLength(4);
  const plain = brief.replace(/[‘’“”]/g, '"');
  for (const { agent, role, about, question, why } of example.questions) {
    expect(plain).toContain(`${agent} (${role}), ${about}: "${question}" ${why}`);
  }
});

test('the example data agrees with itself', () => {
  const { businesses, month, agents } = example;
  expect(sum(businesses.map((business) => business.inCents ?? 0))).toBe(month.inCents);
  expect(month.inCents - month.outCents).toBe(month.profitCents);
  // Revenue per agent, to the nearest euro.
  expect(Math.round(month.inCents / agents.working / 100) * 100).toBe(agents.revenuePerAgentCents);
  const known = new Set(example.industries);
  for (const { industry } of businesses) if (industry) expect(known).toContain(industry);
});
