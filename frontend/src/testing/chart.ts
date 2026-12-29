import type { Chart, ChartAgent } from '../api/agents';

const agent = (name: string, role: string, reportsTo: string | null): ChartAgent => ({
  id: name.toLowerCase(),
  name,
  role,
  face: null,
  reportsTo,
});
const alone = (name: string, who: string, role: string, boss: string | null) => ({
  id: name,
  name,
  reportsTo: boss,
  mixed: false,
  agents: [agent(who, role, boss)],
});

const victoria = agent('Victoria', 'Chief', null);
const auditors = [agent('Iris', 'Guard', null), agent('Otto', 'Checker', null)];

/** R7-Chart, with the agents that the frame names. */
export const chart: Chart = {
  agents: 15,
  headquarters: [victoria, agent('Noah', 'Wealth manager', null)],
  auditors: [...auditors, agent('Vera', 'Security reviewer', null)],
  shared: [
    {
      id: 'ideas',
      name: 'Idea factory',
      reportsTo: 'Victoria',
      mixed: false,
      agents: [agent('Amina', 'Listener', 'Victoria'), agent('Peter', 'Sorter', 'Victoria')],
    },
    alone('Memory', 'Linnea', 'Librarian', 'Victoria'),
  ],
  businesses: [
    {
      id: 'invoices',
      name: 'Invoice check',
      reportsTo: 'Maya',
      mixed: false,
      agents: [
        agent('Maya', 'Manager', null),
        agent('Erik', 'Developer', 'Maya'),
        agent('Clara', 'Ads manager', 'Maya'),
      ],
    },
    alone('Late payments', 'Oliver', 'Manager', null),
    alone('Table notes', 'Paolo', 'Manager', null),
    alone('Quote maker', 'Hanna', 'Manager', null),
    alone('Stock count', 'Viktor', 'Product lead', 'Victoria'),
  ],
};

/** R7-Chart-One. */
export const oneBusiness: Chart = {
  agents: 5,
  headquarters: [victoria],
  auditors,
  shared: [],
  businesses: [
    {
      id: 'orders',
      name: 'Order watch',
      reportsTo: 'Rosa',
      mixed: false,
      agents: [agent('Rosa', 'Manager', 'Victoria'), agent('Leo', 'Outreach', 'Rosa')],
    },
  ],
};
