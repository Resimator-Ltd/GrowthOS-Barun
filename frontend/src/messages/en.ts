/**
 * Every word on screen (D11). The words come from the frames in design/. Where a decision changed
 * them, it is named here.
 */
export const en = {
  /** The name of the browser tab. */
  tab: (title: string) => `${title} | Growth OS`,
  name: 'Growth OS',
  // The menu of every frame. It is fixed (R-40).
  menu: {
    overview: 'Overview',
    map: 'Map',
    inbox: 'Inbox',
    calendar: 'Calendar',
    private: 'Private',
    ideas: 'Ideas',
    lab: 'R&D',
    trading: 'Trading',
    finances: 'Finances',
    memory: 'Memory',
    world: 'World map',
    settings: 'Settings',
    night: 'Night',
    day: 'Day',
  },
  // The titles of pages that differ from the menu: R4-Ideas and R4-Lab.
  pages: {
    ideas: 'Idea factory',
    lab: 'R&D lab',
    // F5
    notBuiltTitle: 'Not built yet',
    notBuiltText: 'This page comes in a later phase.',
  },
  signIn: {
    title: 'Sign in',
    intro: 'One owner, one city. No password: we send a link.',
    email: 'Email',
    emailExample: 'you@example.com',
    send: 'Send me a sign-in link',
    footnote: 'Only you can sign in. Other people can be invited later.',
    sentTitle: 'Check your email',
    // Q10
    sentText: 'If this address can sign in, a link is on its way. It works for 15 minutes, once.',
    another: 'Use another address',
    // F20
    open: 'Open the city',
    oldLinkTitle: 'This link no longer works',
    oldLinkText: 'A link works for 15 minutes, once.',
  },
  errors: {
    // Q10
    notAnAddress: 'This is not an email address. Check the spelling.',
    // F20
    tooManyTries: 'Too many tries. Wait a few minutes, then try again.',
    linkNotSent: 'The link was not sent. Check your connection, then try again.',
    // R1-Overview-Offline
    connectionLost: 'Connection lost',
    tryAgain: 'Try again',
    /** Without the promise that answers are sent later (F21). */
    knownAt: (time: string) => `Showing what we knew at ${time}.`,
  },
} as const;
