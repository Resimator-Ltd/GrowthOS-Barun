const questions = (count: number) => (count === 1 ? '1 question' : `${String(count)} questions`);
const partOf = (count: number, of: number) =>
  `${String(count)} of ${questions(of)} ${count === 1 ? 'is' : 'are'}`;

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
  time: {
    today: 'today',
    yesterday: 'yesterday',
    days: (count: number) => `${String(count)} days`,
    hours: (count: number) => (count === 1 ? '1 hour' : `${String(count)} hours`),
    minutes: (count: number) => (count === 1 ? '1 minute' : `${String(count)} minutes`),
  },
  // R1-Overview-FirstDay, -After, -Clear and -Loading.
  overview: {
    firstDay: 'Your first day',
    waiting: 'Waiting for you',
    decisions: (count: number, since: string) =>
      count === 1
        ? `1 decision, since ${since}`
        : `${String(count)} decisions, the oldest since ${since}`,
    openInbox: 'Open inbox',
    carryOn: "Agents carry on with today's plan.",
    seeAnswers: 'See your answers',
    nothingWaits: (count: number) =>
      count === 0
        ? 'Nothing waits for you.'
        : `Nothing waits for you. You answered ${questions(count)} today.`,
    opening: 'Opening your city',
    emptyCity: 'Your city is empty',
    emptyCityText:
      'The first building goes up when you start an idea. The idea factory can begin today.',
    lookForIdeas: 'Look for ideas',
    doFirst: 'Good to do first',
    doFirstNote: 'Three steps, about ten minutes. You can skip any of them.',
    calendar: 'Connect your calendar',
    calendarNote: 'So calls never land on your meetings',
    budget: 'Set the AI budget',
    budgetNote: 'Nothing is spent before you do',
    whereToLook: 'Tell the idea factory where to look',
    whereToLookNote: 'Industries you like, and ones you avoid',
    willSee: 'What you will see here',
    moneyIn: 'Money in',
    moneyInNote: 'Fills in with your first customer',
    agents: 'Agents working',
    isHere: (name: string, role: string) => `${name} (${role}) is here`,
    businesses: 'Businesses',
    businessesNote: 'Start one from an idea',
    waitingNote: 'Questions arrive here',
    today: 'Today',
    nothingPlanned: 'Nothing planned',
    nothingPlannedText: 'The morning call starts when you have a business.',
    openCalendar: 'Open the calendar',
    chief: 'Your Chief',
    readyToPlan: 'Ready to plan your first day',
  },
  // R1-Inbox and its states.
  inbox: {
    filter: 'Filter',
    filters: {
      all: (count: number) => `All ${String(count)}`,
      money: (count: number) => `Money ${String(count)}`,
      start: (count: number) => `Starts and stops ${String(count)}`,
      access: (count: number) => `Access ${String(count)}`,
    },
    many: (count: number) => `${questions(count)} from your agents.`,
    manyInOrder: (count: number) =>
      `${questions(count)} from your agents. Oldest and most urgent first.`,
    withExpired: (count: number, expired: number) =>
      `${questions(count)}, and ${String(expired)} that expired.`,
    /** Only the one about money is drawn, in R1-Inbox-Filtered. */
    about: {
      money: (count: number, of: number) => `${partOf(count, of)} about money.`,
      start: (count: number, of: number) => `${partOf(count, of)} about starts and stops.`,
      access: (count: number, of: number) => `${partOf(count, of)} about access.`,
    },
    none: 'No questions.',
    opening: 'Opening your questions',
    couldNotOpen: 'Could not open',
    didNotLoad: 'The inbox did not load',
    didNotLoadText:
      'The server did not answer. Your earlier answers are safe, and agents keep waiting.',
    /** What happens with no answer comes from the agent, and goes on in the same sentence. */
    asked: (day: string, time: string, until: string | null, ifNoAnswer: string) =>
      `Asked ${day}, ${time}. With no answer${until === null ? '' : ` by ${until}`}, ${ifNoAnswer}`,
    details: 'Details',
    /** For whoever hears the links one after the other. */
    detailsOf: (question: string) => `Details: ${question}`,
    expired: (day: string, time: string) => `This question expired ${day} at ${time}`,
    undo: 'Undo',
    /** For whoever hears the buttons one after the other. */
    undoWhat: (short: string) => `: ${short}`,
    sentence: (short: string) => `${short}.`,
    answeredToday: 'Answered today',
    at: (name: string, time: string) => `${name}, ${time}`,
    nothingYet: 'Nothing yet.',
    rules: 'Rules you gave',
    rulesText: (count: number) =>
      count === 1
        ? '1 answer is kept as a rule, so agents do not ask twice.'
        : `${String(count)} answers are kept as rules, so agents do not ask twice.`,
    seeRules: 'See them in Memory',
    yourTurn: 'Always your turn',
    yourTurnText:
      'Money, publishing, messages to real people and live trades wait for you, whatever an agent may do alone.',
    emptyTitle: 'Nothing waits for you',
    emptyText: "Agents carry on with today's plan. New questions arrive here and on Overview.",
    backToOverview: 'Back to Overview',
    // R1-Question-Failed, without "Nothing was spent", which the page cannot know.
    notSaved: 'Your answer was not saved',
    notSavedText: (time: string) => `The connection dropped at ${time}. Your choice is still here.`,
    stillHere: 'Your choice is still here.',
    sendAgain: 'Send again',
    // New, by F37: no frame shows an Undo that fails.
    notUndone: 'Your answer was not taken back',
    notUndoneText: 'It still counts.',
  },
  // R1-Question and its states.
  question: {
    asked: (name: string, role: string, about: string, day: string, time: string) =>
      `${name} (${role}), ${about}. Asked ${day} at ${time}.`,
    suggestsYes: (name: string) => `${name} suggests yes`,
    needsBy: (until: string | null) =>
      until === null ? 'needs your answer' : `needs your answer by ${until}`,
    always: 'Always do this',
    deciding: 'What you are deciding',
    why: 'Why',
    cost: 'What it costs',
    noAnswer: 'With no answer',
    answerBy: 'Answer by',
    left: (time: string) => `${time} left`,
    noDeadline: 'No deadline',
    askedAgo: (time: string) => `Asked ${time} ago`,
    proof: 'Proof',
    proofFrom: (names: string, day: string | null, time: string) =>
      `From ${names}, updated ${day === null ? '' : `${day}, `}${time}.`,
    and: ' and ',
    openProof: (name: string) => `Open ${name}`,
    ifYes: 'If you say yes',
    lastTime: 'Last time',
    openInMemory: 'Open in Memory',
    saidYes: 'You said yes',
    saidNo: 'You said no',
    // F17
    countsOnce: 'This answer counts once.',
    isRule: 'This is now a rule. You can change it in Memory.',
    next: 'Next question',
    // R1-Question-Undone, without what the question was about.
    undone: 'Undone. The question is open again.',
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
