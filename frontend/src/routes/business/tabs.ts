/** The parts of a business, in the order of the frame. */
export const tabs = ['now', 'plan', 'product', 'growth', 'ops', 'finance'] as const;
export type Tab = (typeof tabs)[number];

/** What the address says. Anything else is "Now", on which a business opens. */
export const tabOf = (said: unknown): Tab => tabs.find((one) => one === said) ?? 'now';
