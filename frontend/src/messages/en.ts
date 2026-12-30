const questions = (count: number) => (count === 1 ? '1 question' : `${String(count)} questions`);
const agentCount = (count: number) => (count === 1 ? '1 agent' : `${String(count)} agents`);
/** "An" stands before an amount in euros that is read out as eight, eleven or eighteen and so on. */
const article = (amount: string) => {
  const first = /^\D(\d+)/.exec(amount)?.[1] ?? '';
  return first.startsWith('8') || first === '11' || first === '18' ? 'an' : 'a';
};
/** A role inside a sentence. One that begins with letters such as R&D or AI stays as it is. */
const inSentence = (role: string) =>
  /^\p{Lu}(\p{Ll}|$)/u.test(role) ? role.charAt(0).toLowerCase() + role.slice(1) : role;
/** Goes on after a number of agents. */
const someStill = (agents: number, still: number) => {
  if (still === 0) return '';
  return still === agents ? ', stopped or paused' : `, ${String(still)} stopped or paused`;
};
const businessCount = (count: number) =>
  count === 1 ? '1 business' : `${String(count)} businesses`;
const partOf = (count: number, of: number) =>
  `${String(count)} of ${questions(of)} ${count === 1 ? 'is' : 'are'}`;

/** What somebody wrote, as a whole sentence, because our own words follow it. */
function stopped(text: string): string {
  const words = text.trim();
  return /[.!?…]$/.test(words) ? words : `${words}.`;
}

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
    // R7-Chart, R7-Performance, R7-Models, R7-Access, R9-Settings
    chart: 'Company chart',
    performance: 'Agent performance',
    models: 'Models',
    access: 'Costs and access',
    private: 'Private',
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
    /** How long agents worked, as short as in R2-Task. */
    worked: (minutes: number) => {
      const [hours, rest] = [Math.floor(minutes / 60), minutes % 60];
      if (hours === 0) return `${String(rest)} min`;
      return rest === 0 ? `${String(hours)} h` : `${String(hours)} h ${String(rest)} min`;
    },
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
    keyNumbers: 'Key numbers',
    inLive: (agents: number) =>
      `${String(agents)} of them in ${agents === 1 ? 'a live business' : 'live businesses'}`,
    live: (businesses: number) => `${String(businesses)} of them live`,
    toDo: 'For you to do',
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
      'Money, publishing, messages to real people and live trades wait for you, except money moves you allowed in a rule.',
    emptyTitle: 'Nothing waits for you',
    emptyText: "Agents carry on with today's plan. New questions arrive here and on Overview.",
    backToOverview: 'Back to Overview',
    // R1-Question-Failed, without "Nothing was spent", which the page cannot know.
    notSaved: 'Your answer was not saved',
    dropped: (time: string) => `The connection dropped at ${time}.`,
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
    askFirst: 'Ask before you answer',
    saidYes: 'You said yes',
    saidNo: 'You said no',
    // F17
    countsOnce: 'This answer counts once.',
    isRule: 'This is now a rule. You can take it back in Memory.',
    ruleNote: (rule: string) => `${stopped(rule)} You can take this back in Memory.`,
    next: 'Next question',
    // R1-Question-Undone, without what the question was about.
    undone: 'Undone. The question is open again.',
  },
  // R7-Memory and the frames after it, without adding a note
  memory: {
    note: 'What the company knows, and where each thing came from.',
    search: 'Search memory',
    kind: 'Kind',
    kinds: {
      all: (count: number) => `All ${String(count)}`,
      you: (count: number) => `About you ${String(count)}`,
      fact: (count: number) => `Facts ${String(count)}`,
      event: (count: number) => `Events ${String(count)}`,
      method: (count: number) => `Methods ${String(count)}`,
      lesson: (count: number) => `Lessons ${String(count)}`,
    },
    one: { you: 'About you', fact: 'Fact', event: 'Event', method: 'Method', lesson: 'Lesson' },
    latest: 'Latest',
    latestText: 'Newest first. Every line names its source.',
    results: 'Search results',
    found: (count: number, letters: string) =>
      `${count === 1 ? '1 result' : `${String(count)} results`} for "${letters}".`,
    nothingFound: (letters: string) => `Nothing in memory matches "${letters}"`,
    noneOfKind: 'Nothing of this kind yet.',
    otherKind: (count: number) =>
      count === 1
        ? '1 result is of another kind.'
        : `${String(count)} results are of another kind.`,
    noneLeft: 'Nothing is left.',
    empty: 'Nothing remembered yet',
    emptyText: 'Memory fills as you answer questions, make decisions and correct agents.',
    writtenBy: (label: string, name: string, role: string, day: string) =>
      `${label}. Written by ${name} (${role}), ${day}.`,
    yours: (label: string, day: string) => `${label}, ${day}.`,
    only: (name: string) => `Only ${name}`,
    everyoneIn: (business: string) => `Everyone in ${business}`,
    every: (role: string) => `Every ${inSentence(role)}`,
    everyone: 'Everyone',
    more: (text: string) => `More for: ${text}`,
    correct: 'Correct',
    correctThis: 'Correct this',
    whatIsTrue: 'What is true',
    sayWhat: 'Say what is true.',
    oldWording: 'The old wording is kept in the history, with the date you changed it.',
    saveCorrection: 'Save the correction',
    keepOld: 'Keep the old words',
    saved: 'Saved. Agents use the new words.',
    savedAsked: 'Saved. Agents use neither until you say which is right.',
    notSaved: (what: string) => `It was not saved. ${what}`,
    maybeNotSaved: (what: string) => `It may not be saved. ${what}`,
    deleteIt: 'Delete',
    deleteAsk: 'Delete this memory?',
    quoted: (text: string) => `"${stopped(text)}"`,
    deleteText: 'Agents stop using it at once. This cannot be undone after 7 days.',
    delete: 'Delete the memory',
    keep: 'Keep it',
    deleted: 'Deleted. Agents no longer use it.',
    ruleAsk: 'Take this rule back?',
    ruleText: 'It ends at once. It can come back for 7 days, but only as a note.',
    ruleEnd: 'Take the rule back',
    ruleKeep: 'Keep the rule',
    ruleEnded: 'The rule has ended.',
    ruleCounts: 'The rule still counts',
    ruleMayCount: 'The rule may still count',
    notDeleted: 'It was not deleted',
    maybeNotDeleted: 'It may not be deleted',
    gone: 'This memory was deleted meanwhile',
    deletedTitle: 'Deleted',
    deletedText: 'Each of them can come back for 7 days.',
    until: (day: string, time: string) => `Until ${day}, ${time}`,
    bringBack: 'Bring it back',
    bringBackThis: (text: string) => `Bring it back: ${text}`,
    notBack: 'It did not come back',
    maybeNotBack: 'It may not be back',
    disagree: 'Two facts disagree',
    disagreeText: 'Agents will not use either until you say which is right.',
    right: 'This one is right',
    rightIs: (text: string) => `This one is right: ${text}`,
    both: 'Both are right',
    oneIsRight: 'Settled. The other one is deleted.',
    oneIsRightAsked: 'The other one is deleted. Another fact still disagrees.',
    bothRight: 'Settled. Agents use both.',
    bothRightAsked: 'These two are settled. Another fact still disagrees.',
    notSettled: 'It was not settled',
    maybeNotSettled: 'It may not be settled',
    private: 'Private stays private',
    privateText: 'Nothing from the private side is kept here.',
  },
  // R8-Command, without calling and asking
  command: {
    title: 'Go to',
    placeholder: 'Go to a page, a business or an agent',
    escape: 'Esc',
    page: 'Page',
    questions,
    business: (about: string) => `Business, ${about}`,
    agent: (role: string, where: string) => `${role}, ${where}`,
    look: 'Change the look',
    nothing: 'Nothing is called that.',
    loading: 'Loading businesses and agents',
    missing: 'Not all businesses and agents are here. Check your connection.',
  },
  // R7-Models, R2-Agent-Model and R2-Agent-Model-Switched
  access: {
    note: 'Where the models of the agents come from, and what the AI costs.',
    providers: 'Model providers',
    providersText: "Where the agents' models come from. Each agent's model is chosen in Models.",
    openModels: 'Open Models',
    hosted: {
      'in-eu': 'Hosted in the EU.',
      'outside-eu': 'Hosted outside the EU, so no personal data.',
      'eu-and-efta': 'Hosted in the EU and EFTA.',
      both: 'Hosted in the EU and outside it. What runs outside never sees personal data.',
    },
    provider: (inUse: number, ...rest: string[]) =>
      [`${inUse === 1 ? '1 model' : `${String(inUse)} models`} in use.`, ...rest].join(' '),
    cost: (cost: string) => `${cost} this month.`,
    costOfLimit: (cost: string, limit: string, others: string | null) =>
      `${cost} of ${article(limit)} ${limit} limit${others === null ? '' : `, and ${others}`}.`,
    onBackups: (agents: number) =>
      agents === 1 ? '1 agent is on its backup.' : `${agentCount(agents)} are on their backups.`,
    state: { connected: 'Connected', off: 'Not connected' },
    byKey: 'Not connected. By key.',
    noKey: 'Not connected, so none of its models is asked.',
    connect: 'Connect',
    connectOne: (name: string) => `Connect ${name}`,
    add: 'Add a model provider',
    which: 'Provider',
    key: 'Key',
    pasteKey: 'Paste the key from the provider',
    keyHint: 'Typed once and stored encrypted. It is never shown again, to you or to any agent.',
    /** What a list calls the provider. Elsewhere its name is enough. */
    listed: (name: string) =>
      name === 'Anthropic'
        ? 'Anthropic, Claude models'
        : name === 'Google'
          ? 'Google, Gemini models'
          : name,
    /** What the owner should know or set at the provider itself, by the name of the provider. */
    first: {
      Mistral:
        'First turn off training with your API data in the admin panel of Mistral. Growth OS cannot see or change that.',
      OpenAI:
        'OpenAI bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ. OpenAI keeps what agents send for up to 30 days, or longer when it suspects misuse.',
      Anthropic:
        'The key is from the Claude Console. Anthropic bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ. Anthropic keeps what agents send for up to 30 days, or longer when it suspects misuse.',
      DeepSeek:
        'DeepSeek stores data in China and may train its models with it, so first turn off "Improve the model for everyone" in your account there. It bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ.',
      Google:
        'Google may store what agents send in any country where it has facilities, keeps it for 55 days to find misuse, and does not train its models with it. Its prices are in dollars. Growth OS counts a dollar as €0.95, so the bill can differ.',
    } as Partial<Record<string, string>>,
    connectAndTest: 'Connect and test',
    noKeyYet: 'Paste the key first.',
    keyRefused: (name: string) =>
      `${name} refused this key. Check that it was copied whole, then paste it again.`,
    notConnected: (name: string, what: string) => `${name} was not connected. ${what}`,
    maybeNotConnected: (name: string, what: string) => `${name} may not be connected. ${what}`,
    isConnected: (name: string) => `${name} is connected`,
    nobodyUsesIt: 'No agent uses its models yet. Choose them in Models.',
    alreadyUsed: 'Its models that agents use are asked from now on.',
    connectedMeanwhile: (name: string) =>
      `${name} was connected in another window meanwhile. This key and this limit were not kept.`,
    keySaved: (day: string) => `Saved on ${day}. It is never shown.`,
    replaceKey: 'Replace the key',
    replaceKeyOf: (name: string) => `Replace the key of ${name}`,
    replaceText: (name: string) =>
      `The old key works until the new one was tried, and is deleted then. At ${name} it stays valid until you end it there.`,
    testAndReplace: 'Test and replace',
    keepKey: 'Keep the old key',
    keyReplaced: (name: string) => `${name} works with the new key.`,
    keyStays: (what: string) => `The key was not replaced. ${what}`,
    keyMayStay: (what: string) => `The key may not be replaced. ${what}`,
    manage: 'Manage',
    manageOne: (name: string) => `Manage ${name}`,
    atLimit: (name: string) => `${name} is at its limit`,
    atLimitText: (used: string, onBackups: number, waiting: number, until: string) =>
      [
        used,
        ...(onBackups === 0
          ? []
          : [
              onBackups === 1
                ? '1 agent works with its backup.'
                : `${agentCount(onBackups)} work with their backups.`,
            ]),
        ...(waiting === 0
          ? []
          : [
              waiting === 1
                ? '1 agent has work without a backup from another provider, and that work stops.'
                : `${agentCount(waiting)} have work without a backup from another provider, and that work stops.`,
            ]),
        `Raise the limit, or leave it until ${until}.`,
      ].join(' '),
    usedOf: (used: string, limit: string) => `${used} of ${limit} this month.`,
    raise: 'Raise the limit',
    nearLimit: (name: string) => `${name} is near its limit`,
    nearLimitText: (used: string) =>
      `${used} At the limit, agents move to their backups and you are asked.`,
    changeLimit: 'Change the limit',
    where: 'Where it runs',
    runs: {
      'in-eu': 'In the EU',
      'outside-eu': 'Outside the EU. Its models never see personal data.',
      'eu-and-efta': 'In the EU, Norway, Iceland, Liechtenstein and Switzerland.',
      both: 'In the EU and outside it. What runs outside never sees personal data.',
    },
    usedBy: 'Used by',
    nobody: 'No agent yet',
    agents: (count: number) => agentCount(count),
    limit: 'Limit a month',
    limitHint: 'At the limit, agents move to their backups and you are asked.',
    saveLimit: 'Save the limit',
    keepLimit: 'Keep the limit',
    noLimitNow: 'Not now',
    wholeLimit: 'Write a whole amount above 0.',
    limitTooLarge: (most: string) => `Use at most ${most}.`,
    limitMeanwhile: (limit: string) => `Meanwhile the limit is ${limit}. Save again to replace it.`,
    limitSaved: (name: string, limit: string) => `${name} may now cost ${limit} a month.`,
    limitNotSaved: (what: string) => `The limit was not saved. ${what}`,
    limitMaybeNot: (what: string) => `The limit may not be saved. ${what}`,
    lastUsed: (when: string) => `Last used ${when}.`,
    lastDay: (day: string, time: string) => `${day} ${time}`,
    notUsed: 'Not used yet.',
    emptyText: 'Agents need a model to do any work.',
    spend: 'AI spend this month',
    all: 'All agents',
    of: (spent: string, limit: string) => `${spent} of ${limit}`,
    spentOf: (spent: string, limit: string) => `All agents spent ${spent} of ${limit}`,
    spendText: 'The limit is that of all agents together. Each one has its own.',
    left: (rest: string) => `${rest} left this month`,
    allUsed: 'Nothing left this month',
    groups: {
      businesses: 'Businesses',
      'shared-teams': 'Shared teams',
      headquarters: 'Headquarters and auditors',
    },
    group: (name: string, agents: number) =>
      agents === 0 ? name : `${name}, ${agentCount(agents)}`,
    who: 'Who may use what',
    whoText: 'Each agent only reaches the tools named for it.',
    perTask: 'Cost per finished task',
    thisMonth: 'This month',
    lastMonth: 'Last month',
    noTask: 'No task yet',
    noTaskBefore: 'No task',
    notLoaded: 'Costs and access could not be loaded',
    notLoadedText: 'The agents keep working inside their limits. Only this page is missing.',
  },
  models: {
    note: 'Which model does which work, and what it costs.',
    counts: (writing: number, deciding: number, providers: number) =>
      [
        writing === 1 ? '1 language model' : `${String(writing)} language models`,
        ...(deciding === 0
          ? []
          : [deciding === 1 ? '1 decision model' : `${String(deciding)} decision models`]),
      ].join(' and ') +
      ` from ${providers === 1 ? '1 provider' : `${String(providers)} providers`}`,
    total: (counts: string, cost: string) => `${counts}, ${cost} this month.`,
    under: (one: string) => `Under ${one}`,
    and: (...amounts: string[]) => (amounts.length === 0 ? '€0' : amounts.join(' and ')),
    quiet: (provider: string, since: string) => `${provider} has not answered since ${since}`,
    dayAt: (day: string, time: string) => `${day}, ${time}`,
    onBackup: (count: number) => {
      if (count === 0) return 'No agent works with its backup.';
      return count === 1
        ? '1 agent works with its backup.'
        : `${agentCount(count)} work with their backups.`;
    },
    byModel: 'By model',
    byModelText: 'Models hosted outside the EU never see personal data.',
    modelColumns: ['Model', 'Provider and place', 'Used for', 'Agents', 'This month'],
    place: (provider: string, inEu: boolean) =>
      `${provider}, ${inEu ? 'in the EU' : 'outside the EU'}`,
    doesNotAnswer: 'Does not answer',
    unused: 'Nothing yet',
    onlyBackup: 'Only as a backup',
    andBackup: (work: string) => `${work}, and as a backup`,
    decides: (does: string) => `${does}. A decision model, not a language model`,
    /** The table can be wider than its place. */
    scrolls: (table: string) => `${table}, table`,
    byAgent: 'By agent',
    byAgentText: (business: string, count: number) =>
      `${business}. ${count === 1 ? '1 kind' : `${String(count)} kinds`} of work. Open an agent to change a model.`,
    agentColumns: ['Agent', 'Work', 'Model', 'Backup', 'This month'],
    business: 'Business',
    noBusiness: 'No single business',
    noWork: 'No agent has a model yet.',
    rules: 'Rules',
    ruleTexts: [
      {
        title: 'Personal data stays in the EU',
        text: 'A model that is hosted elsewhere is refused for work with personal data.',
      },
      {
        title: 'Always keep a backup',
        text: 'If a model does not answer, the backup takes over.',
      },
    ],
    providers: 'Providers',
    provider: (inUse: number, cost: string) =>
      `${inUse === 1 ? '1 model' : `${String(inUse)} models`} in use. ${cost} this month.`,
    empty: 'No model provider is connected',
    emptyText:
      'Agents need a model to do any work. Connect a provider, then choose which model does which work.',
    addProvider: 'Add a provider',
    notLoaded: 'The models could not be loaded',
    notLoadedText: 'The agents keep working with the models they have. Only this page is missing.',
    oneForEach: 'One for each kind of work.',
    pair: (model: string, backup: string) => `${model}. Backup: ${backup}.`,
    gone: 'A model that is gone',
    thisMonth: (cost: string) => `${cost} this month.`,
    forEvery: 'Models for every agent',
    noneSet: (name: string) => `No AI model is set for ${name} yet, so no work can start.`,
    askFor: (kind: string) => `A model for ${kind}`,
    answers: 'answers to your questions',
    checking: 'checking the work of others',
    personal:
      'This work holds personal data, so only models in the EU that are allowed to see it may do it.',
    notPersonal: 'This work holds no personal data, so every connected model may do it.',
    notPersonalAtAll: 'This work holds no personal data.',
    notPersonalNotAll: 'This work holds no personal data, so models outside the EU may do it too.',
    model: 'Model',
    inUse: (cost: string) => `In use now. ${cost} this month.`,
    wouldCost: (cost: string) =>
      `${cost.startsWith('Under') ? cost : `About ${cost}`} for the work of this month.`,
    mayNot: 'May not do this work',
    outside: 'It runs outside the EU.',
    notAllowed: 'It is not allowed to see personal data.',
    otherCurrency: (name: string) => `It is paid in another currency than the limit of ${name}.`,
    backup: 'Backup',
    backupText: 'Takes over if the first model does not answer.',
    noBackup: 'No other model may do this work, so there is no backup. Nothing can be changed.',
    use: 'Use this model',
    keep: 'Keep it as it is',
    uses: (name: string, model: string, kind: string) =>
      `${name} uses ${model} for ${kind} from the next task.`,
    hasBackup: (name: string, model: string, kind: string) =>
      `${name} has ${model} as the backup for ${kind} from the next task.`,
    meanwhile: 'Another model was chosen meanwhile',
    notChanged: (what: string) => `Nothing was changed. ${what}`,
    maybeNot: (what: string) => `It may not be changed. ${what}`,
    notUndone: 'The model was not changed back',
    maybeNotUndone: 'The model may not be changed back',
  },
  // R2-Biz-Plan, R2-Biz-Goal and R2-Biz-NoPlan
  business: {
    parts: 'Parts of this business',
    tabs: {
      now: 'Now',
      plan: 'Plan and results',
      product: 'Product',
      growth: 'Growth',
      ops: 'Operations',
      finance: 'Finance',
    },
    inProduction: 'In production',
    // R2-Biz-Now-Plain and the frames after it, without what waits for later steps (F81)
    lastDecision: 'Last decision',
    // R2-Biz-Focus-Plain and R2-Biz-FocusSet-Plain (F82)
    focus: 'Focus',
    newFocus: (text: string) =>
      `New focus: ${stopped(text)} Each agent reads it with its next step.`,
    focusSet: (business: string) => `Focus set for ${business}.`,
    focusNotSet: 'The focus was not set',
    focusMaybeNotSet: 'The focus may not be set',
    focusNotUndone: 'The focus still counts',
    focusMaybeNotUndone: 'The focus may still count',
    team: 'Team',
    needsYou: 'What needs you',
    agents: (agents: number) => (agents === 1 ? 'agent' : 'agents'),
    allPaused: (finishing: number) =>
      finishing === 0
        ? 'Paused. Nobody starts anything new.'
        : `Paused. ${agentCount(finishing)} still ${finishing === 1 ? 'finishes' : 'finish'} a step.`,
    standing: (of: {
      working: number;
      waiting: number;
      stuck: number;
      paused: number;
      stopped: number;
      idle: number;
    }) => {
      const parts = [
        [of.working, 'at a task'],
        [of.waiting, of.waiting === 1 ? 'waits for you' : 'wait for you'],
        [of.stuck, 'stuck'],
        [of.paused, 'paused'],
        [of.stopped, 'stopped'],
        [of.idle, 'free'],
      ] as const;
      const said = parts.filter(([count]) => count > 0);
      if (said.length === 0) return 'Nobody works here yet.';
      return `${said.map(([count, does]) => `${String(count)} ${does}`).join(', ')}.`;
    },
    stands: (stand: string, task: string | null) => (task === null ? stand : `${stand}. ${task}`),
    pause: 'Pause this business',
    pauseIt: 'Pause it',
    keepRunning: 'Keep it running',
    /** Everybody stops, also whoever answers customers. The gate still does what has a yes already (F50). */
    pauseText: (agents: number) => {
      const start = 'start nothing new. Nothing is deleted.';
      if (agents === 0) return `Its agents ${start}`;
      if (agents === 1)
        return 'Its agent finishes the step in progress and starts nothing new. Nothing is deleted.';
      return `${agents === 2 ? 'Both' : `All ${String(agents)}`} agents finish the step in progress and ${start}`;
    },
    pausing: {
      keeps: ['Still happens', 'What you already approved'],
      stops: ['Stops', 'New steps and new tasks, also of shared teams'],
      startAgain: ['Start again', 'Any time, from this page'],
    },
    startsNothing: 'Agents start nothing new. What you already approved still happens.',
    about: (place: string | null, does: string, still: number) =>
      `${place === null ? does : `${place}, ${inSentence(does)}`}${
        still === 0 ? '' : `, ${agentCount(still)} stopped or paused`
      }`,
    loading: ['Team goals', 'Today', 'Results'],
    // The mark says how it goes, with a comma after it.
    health: (stage: string) => inSentence(stage),
    noPlan: 'No plan for today yet',
    noPlanText: 'The work of an agent stands here as soon as it has a task.',
    nothingToday: 'No work today.',
    work: (
      who: string,
      state: 'doing' | 'next' | 'waiting' | 'sent-back' | 'still' | 'done' | 'failed',
    ) =>
      `${who}, ${
        {
          doing: 'doing now',
          next: 'next',
          waiting: 'waits for you',
          'sent-back': 'sent back',
          still: 'stopped or paused',
          done: 'done',
          failed: 'failed',
        }[state]
      }`,
    wentWell: 'What went well',
    wentWrong: 'What went wrong',
    nothing: 'Nothing so far.',
    learned: (what: string) => `Learned: ${what}`,
    teamGoal: 'Team goal',
    noGoal: 'No goal yet.',
    notMeasured: (target: number) =>
      `Target ${target.toLocaleString('en-GB')}. Nothing has measured it yet.`,
    from: (source: string, day: string | null, time: string) =>
      day === null ? `From ${source}, ${time}.` : `From ${source}, ${day} at ${time}.`,
    changeGoal: 'Change the goal',
    setGoal: 'Set a goal',
    changeTitle: 'Change the team goal',
    setTitle: 'Set the team goal',
    goal: 'Goal',
    target: 'Target',
    nowAt: (amount: number) => `Now ${amount.toLocaleString('en-GB')}.`,
    saveGoal: 'Save the goal',
    keepGoal: 'Keep the goal',
    noGoalNow: 'Not now',
    sayGoal: 'Say what the team should reach.',
    wholeNumber: 'Write a whole number above 0.',
    tooLarge: 'Use at most 1,000,000,000.',
    meanwhile: (goal: string, target: number) =>
      `Meanwhile the goal is "${goal}" with the target ${target.toLocaleString('en-GB')}. Save again to replace it.`,
    saved: 'The goal is saved.',
    notSaved: (what: string) => `The goal was not saved. ${what}`,
    maybeNot: (what: string) => `The goal may not be saved. ${what}`,
    thisWeek: 'This week',
    withProof: 'Tasks with proof',
    sentBack: 'Sent back by you',
  },
  // R2-Map-List, without money, goals and what waits for later phases
  map: {
    find: 'Find a business or a place',
    open: 'Open',
    openPlace: (name: string) => `Open ${name}`,
    ideas: 'Idea factory',
    ideasText: 'Finds problems people pay to solve.',
    lab: 'R&D lab',
    labText: 'Finds better ways to run everything.',
    production: 'Production',
    productionText: (businesses: number) => {
      if (businesses === 0) return 'Businesses are validated, designed and built here.';
      return businesses === 1
        ? '1 business being validated, designed or built.'
        : `${String(businesses)} businesses being validated, designed and built.`;
    },
    businesses: (count: number) => `${businessCount(count)}.`,
    others: 'Without an industry',
    headquarters: 'Headquarters',
    headquartersText: (chief: { name: string; role: string } | null, agents: number) => {
      if (!chief) return 'Nobody works here yet.';
      const lead = `${chief.name} (${chief.role})`;
      if (agents < 2) return `${lead}.`;
      return `${lead} and ${agents === 2 ? '1 other' : `${String(agents - 1)} others`}.`;
    },
    private: 'Private home',
    privateText: 'News, email and your own posts. Only you see it.',
    stage: {
      Brief: 'Brief',
      Validating: 'Validating',
      Designing: 'Designing',
      Building: 'Building',
      Launching: 'Launching',
      Selling: 'Selling',
      Growing: 'Growing',
    },
    running: { partly: 'Partly running', fully: 'Fully running' },
    allStill: 'Stopped or paused',
    paused: 'Paused',
    agentsHere: (agents: number, still: number) =>
      `${agentCount(agents)}${someStill(agents, still)}`,
    teams: (count: number, still: number) => {
      const teams = count === 1 ? 'in 1 team' : `in ${String(count)} teams`;
      return still === 0 ? teams : `${teams}, ${agentCount(still)} stopped or paused`;
    },
    decisions: (count: number) => {
      if (count === 0) return 'Decisions for you';
      return count === 1 ? '1 decision for you' : `${String(count)} decisions for you`;
    },
    nothingWaits: 'Nothing waits for you here.',
    now: 'Happening now',
    agents: (agents: number, businesses: number, still: number) => {
      const all = `${agentCount(agents)} in ${businessCount(businesses)}`;
      if (still > 0 && still === agents) return `${all}, all stopped or paused`;
      return `${all}${someStill(agents, still)}`;
    },
    nobodyNow: 'Nobody is at a task right now.',
    doing: (title: string, business: string) => `${title}, ${business}`,
    nothingFound: (letters: string) => `No business or place matches "${letters}"`,
    nothingFoundText: 'Check the spelling, or look for another word.',
    clear: 'Clear the search',
    kind: { industry: 'Industry', business: 'Business' },
    // R2-Industry-Plain and R2-Industry-One-Plain
    wholeCity: 'Whole city',
    itsBusinesses: 'Businesses',
    inIndustry: 'In this industry',
    fullyRunning: (count: number, running: number) => {
      const all = businessCount(count);
      if (count === 1) return running === 1 ? `${all}, fully running` : all;
      if (running === 0) return `${all}, none fully running`;
      if (running < count) return `${all}, ${String(running)} fully running`;
      return `${all}, ${count === 2 ? 'both' : 'all'} fully running`;
    },
    alsoStage: (stage: string) => `, ${stage.toLowerCase()}`,
  },
  // R7-Chart and the frames after it, without cost and hiring
  chart: {
    opening: 'Opening the chart',
    count: agentCount,
    note: (agents: number) => `Who reports to whom. ${agentCount(agents)}.`,
    you: 'You',
    owner: 'The owner',
    ownerDoes: 'Decides, and approves money and publishing',
    headquarters: 'Headquarters',
    auditors: 'Auditors',
    auditorsNote: 'Report to you, not to the managers',
    shared: 'Shared teams',
    reports: (agents: number, boss: string | null) =>
      `${agents === 1 ? 'Reports' : 'Report'} to ${boss ?? 'you'}`,
    team: (agents: number, boss: string | null) =>
      agents === 1
        ? `1 agent, reports to ${boss ?? 'you'}`
        : `${String(agents)} agents, report to ${boss ?? 'you'}`,
    businesses: 'Businesses',
    oneBusiness: 'One business so far.',
    oneBusinessAlone: 'One business so far. Shared teams appear when there are two.',
    someBusinesses: (some: number, all: number) =>
      `Showing ${String(some)} of ${String(all)}, the largest first.`,
    allBusinesses: (all: number, agents: number) =>
      `All ${String(all)} businesses, ${String(agents)} agents.`,
    showAll: (all: number) => `All ${String(all)}`,
    showFew: (few: number) => `Show ${String(few)}`,
    nobody: 'No agents yet',
    nobodyText: 'They stand here as soon as there is one.',
  },
  // R2-Agent and the frames after it
  agent: {
    /** While the server has not said which one it is. */
    title: 'Agent',
    learned: (name: string) => `What ${name} learned`,
    learnedFrom: (source: string) => `${source}.`,
    name: (name: string, role: string) => `${name} (${role})`,
    note: (about: string | null, team: string, since: string) =>
      `${about === null || about === team ? '' : `${about}, `}${team}. Works since ${since}.`,
    more: (name: string) => `More for ${name}`,
    now: 'Now',
    nothing: 'Nothing to do right now',
    started: (moment: string) => `Started ${moment}.`,
    openTask: 'Open the task',
    stands: { paused: 'Paused', stopped: 'Stopped', stuck: 'Stuck', idle: 'Free' },
    results: 'Results this month',
    withProof: 'Tasks with proof',
    latest: 'Latest tasks',
    noTasks: 'No tasks yet.',
    running: (moment: string) => `Running since ${moment}`,
    still: (moment: string) => `Stopped or paused, started ${moment}`,
    done: (day: string) => `Done ${day}`,
    failed: (day: string) => `Failed ${day}`,
    sentBack: 'Sent back',
    proof: (what: string) => `Proof: ${what}`,
    openQuestion: 'Open the question',
    stuck: (name: string) => `${name} is stuck`,
    allStopped: 'You stopped all agents',
    businessPaused: (business: string) => `${business} is paused`,
    openBusiness: (business: string) => `Open ${business}`,
    startsWithTeam: (name: string) => `${name} goes on when you start the team again.`,
    openSettings: 'Open Settings',
    // What an agent may do
    mayDo: (name: string) => `What ${name} may do`,
    levels: { suggest: 'Suggest', ask: 'Ask', report: 'Act and report', act: 'Act' },
    does: {
      suggest: 'Can only propose.',
      ask: 'Prepares the work and waits for a yes.',
      report: 'Does the work and tells you.',
      act: 'Does the work and logs it.',
    },
    itDoes: {
      suggest: 'It can only propose.',
      ask: 'It prepares the work and waits for a yes.',
      report: 'It does the work and tells you.',
      act: 'It does the work and logs it.',
    },
    always:
      'Money, publishing, messages to real people and live trades wait for you, except money moves you allowed in a rule.',
    alwaysAll:
      'Money, publishing, messages to real people and live trades wait for you at every level, except money moves you allowed in a rule.',
    changePermission: 'Change permission',
    doAlone: (name: string) => `What may ${name} do alone?`,
    level: 'Permission level',
    saveLimits: 'Save the limits',
    keepLevel: 'Keep it as it is',
    notSaved: 'It was not saved',
    maybeNotSaved: 'It may not be saved',
    saved: (name: string) => `Saved. It counts from ${name}'s next step.`,
    // Pausing
    pause: (name: string) => `Pause ${name}`,
    pauseAsk: (name: string) => `Pause ${name}?`,
    /** The gate still does what has a yes already (F50). */
    pauseText: (name: string) =>
      `${name} finishes the step in progress and starts nothing new. What you already approved still happens.`,
    keepWorking: (name: string) => `Keep ${name} working`,
    pausedAt: (day: string | null, time: string) =>
      `Paused by you ${day === null ? '' : `${day} `}at ${time}`,
    startsNothing: (name: string) =>
      `${name} starts nothing new. What you already approved still happens.`,
    startAgain: 'Start again',
    mayStillWork: (name: string) => `${name} may still be working`,
    notStarted: (name: string) => `${name} did not start again`,
    mayWorkAgain: (name: string) => `${name} may be working again`,
    worksWith: 'Works with',
  },
  // R3-Ask and the frames after it, without what waits for later steps (F65)
  asking: {
    title: 'Ask',
    who: 'Who answers',
    best: 'Whoever knows best',
    agent: (name: string, role: string, about: string | null) =>
      `${name} (${role})${about === null ? '' : `, ${about}`}`,
    bestAnswers: (name: string, role: string) =>
      `${name} (${role}) answers, or passes it to whoever knows best.`,
    answers: (name: string, role: string) => `${name} (${role}) answers.`,
    askChief: 'Ask the Chief',
    ask: (name: string) => `Ask ${name}`,
    anything: 'Ask anything about the company',
    anythingText:
      'The answer shows who looked it up, the steps they took and where the numbers come from.',
    nobody: 'Nobody is there to ask.',
    nobodyText: 'You can ask as soon as an agent works here.',
    lately: 'Asked lately',
    wouldYouDo: 'What would you do?',
    looking: 'Looking it up',
    from: 'Where this comes from',
    updated: (day: string | null, time: string) =>
      `Updated ${day === null ? '' : `${day}, `}${time}`,
    guessFree: 'This is a guess-free answer',
    guessFreeText: 'When agents do not know, they say so. They do not fill the gap.',
    noAnswer: 'There is no answer',
    notSent: 'Your question was not sent',
    maybeNotSent: 'Your question may not be sent',
    makeTask: 'Turn this into a task',
    askMore: 'Ask more',
    leaveIt: 'Leave it',
    writing: 'Writing the task',
    noTask: 'There is no task',
    maybeNoTask: 'There may be no task yet',
    task: (name: string | null, title: string) =>
      `Task${name === null ? '' : ` for ${name}`}: ${inSentence(title)}.`,
    /** Goes on after the task. */
    needsYes: (does: string) => `It needs your yes because it ${does}.`,
    andLast: (others: string, last: string) => `${others} and ${last}`,
    /** What a task does that needs the yes. */
    does: {
      money: 'moves money',
      liveTrade: 'trades with real money',
      message: 'writes to real people',
      publish: 'publishes something',
    },
    startsSoon: 'You said yes, so it starts soon.',
    wasStopped:
      'Everything was stopped before it started. You are asked again when the team starts.',
    hasStarted: 'It has started.',
    doesNotStart: 'It does not start.',
    taskWaits: (name: string | null) =>
      `Task written${name === null ? '' : ` for ${name}`}. It waits for your yes.`,
  },
  // R2-Task and the frames after it
  task: {
    /** While the server has not said which one it is. */
    title: 'Task',
    differently: 'Do this differently next time',
    lessonWords: 'The lesson, in your words',
    whoFollows: 'Who should follow it?',
    everyRole: (role: string) => `Every ${inSentence(role)}, in every business`,
    saveLesson: 'Save the lesson',
    noLesson: 'Close without saving',
    sayLesson: 'Say what to do differently.',
    lessonUnsure: 'It may not be saved. Look in Memory before you save it again.',
    lessonFor: (name: string) => `Lesson saved for ${name}.`,
    lessonForAllIn: (business: string) => `Lesson saved for everyone in ${business}.`,
    lessonForRole: (role: string) => `Lesson saved for every ${inSentence(role)}.`,
    openMemory: 'Open Memory',
    note: (name: string, role: string, about: string | null, where: string) =>
      `${name} (${role})${about === null ? '' : `, ${about}`}. ${where}`,
    moment: (day: string | null, time: string) => (day === null ? time : `${day}, ${time}`),
    runningSince: (moment: string) => `Running since ${moment}.`,
    standsStill: (moment: string) => `Stopped or paused. Started ${moment}.`,
    doneAt: (day: string, time: string) => `Done ${day} at ${time}.`,
    failedAt: (day: string, time: string) => `Failed ${day} at ${time}.`,
    sentBackBy: (who: string, moment: string) => `Sent back by ${who} at ${moment}.`,
    you: 'you',
    needsAnswer: 'Needs your answer.',
    waits: (name: string) => `${name} needs your answer`,
    openQuestion: 'Open the question',
    steps: 'Steps taken',
    proof: 'Proof',
    proofNote: 'An agent never says done without proof: a link, a number or a picture.',
    proofLater: 'Comes when the task is done.',
    soFar: (number: string) => `So far: ${number}.`,
    number: 'A number',
    link: 'A link',
    picture: 'A picture',
    openProof: 'Open the proof',
    openIn: (host: string) => `Open in ${host}`,
    why: 'Why',
    who: 'Who',
    did: 'Did the work',
    checks: 'Checks the work',
    cost: 'Cost',
    ai: 'AI',
    time: 'Time',
    failed: (name: string) => `${name} could not finish this`,
    tryAgain: (name: string) => `Let ${name} try again`,
    notStarted: (name: string) => `${name} did not start again`,
    sendBack: 'Send it back',
    sendBackTo: (name: string) => `Send it back to ${name}`,
    whatToChange: 'What should change?',
    sayWhat: 'Say what should change.',
    tooLong: 'Use at most 2,000 letters.',
    startsAfter: (name: string) =>
      `${name} starts again in a few seconds. Until then you can undo it.`,
    /** The frame says "Cancel". A button says what comes of it (R-38). */
    leave: 'Leave it done',
    notSent: (what: string) => `It was not sent. ${what}`,
    maybeNotSent: (what: string) => `It may not have arrived. ${what}`,
    notSentBack: 'It was not sent back',
    sentThisBack: (who: string) => (who === 'you' ? 'You sent this back' : `${who} sent this back`),
    quoted: (text: string) => `"${text}"`,
    startsSoon: (name: string) => `${name} starts again in a moment.`,
    again: (name: string) => `${name} is working on it again.`,
    sent: (name: string) => `Sent back to ${name}.`,
    undone: 'Undone. The task stays done.',
    undoTooLate: 'Your Undo came too late',
    notUndone: 'It was not undone',
    maybeNotUndone: 'Your Undo may not have arrived',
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
  settings: {
    // F16: without the alerts and the call time, which come later.
    note: 'Day or night, language, and one button that stops all agents.',
    look: 'Look',
    dayOrNight: 'Day or night',
    day: 'Day',
    night: 'Night',
    auto: 'Follow the sun',
    autoNote: 'Night from sunset in Helsinki',
    language: 'Language',
    english: 'English',
    languageNote: 'Agents answer in the language you write in.',
    // The notes leave out the counts that no page has yet.
    company: 'The company',
    agents: 'Agents',
    agentsNote: 'Company chart, hiring, reviews',
    performance: 'Performance',
    performanceNote: 'An index for each agent.',
    models: 'Models',
    modelsNote: 'Which model does which work.',
    access: 'Costs and access',
    accessNote: 'Connections, limits. Keys are never shown.',
    private: 'Private settings',
    privateNote: 'Only you see them',
    device: 'This device',
    signedInAs: (email: string) => `Signed in as ${email}.`,
    signOut: 'Sign out',
    // F46
    stillSignedIn: 'You are still signed in. Check your connection, then try again.',
  },
  // R8-Settings, R8-Stop-Confirm, R8-Stopping, R8-Stopped and R8-Stop-Offline
  stop: {
    title: 'Emergency stop',
    text: 'Stops every agent in every business at once. Nothing is sent, spent, published or traded after you press it. Products keep running for customers.',
    button: 'Stop all agents',
    command: 'Also reachable with Ctrl K, then "stop".',
    ask: (agents: string) => `Stop all ${agents} agents?`,
    askAll: 'Stop all agents?',
    askText:
      'Every agent stops within a minute. Nothing is sent, spent, published or traded after that.',
    keepsRunning: 'Keeps running',
    keepsRunningText: 'The products, for customers. Billing.',
    stops: 'Stops',
    stopsText: 'All work, calls, ads changes and paper trades',
    startAgain: 'Start again',
    /** For who cannot see which row the button stands in. */
    startTeam: (team: string) => `Start again: ${team}`,
    startAgainText: 'One team at a time, by you',
    keep: 'Keep them working',
    stopping: 'Stopping all agents',
    agentsStopped: 'Agents stopped',
    wait: 'Stopping',
    stoppingText:
      'Each agent finishes the line it is writing, saves, and stops. This takes under a minute.',
    allStopped: 'All agents are stopped',
    allOf: (agents: string) => `All ${agents} agents are stopped`,
    at: (time: string) => `at ${time}`,
    on: (day: string, time: string) => `on ${day} at ${time}`,
    stoppedText: (when: string) =>
      `Stopped by you ${when}. Nothing is sent, spent, published or traded. Products keep running for customers. Start teams again one by one.`,
    // F46
    someOf: (stopped: string, of: string) => `${stopped} of ${of} agents are stopped`,
    someText: (when: string) => `Stopped by you ${when}. Start teams again one by one.`,
    oneByOne: 'Start again, one team at a time',
    byItself: 'Nothing starts by itself.',
    waiting: 'Waiting for the connection.',
    team: (agents: string) => (agents === '1' ? '1 agent. Stopped.' : `${agents} agents. Stopped.`),
    moreTeams: (teams: string) => `${teams} more teams`,
    numbers: ['Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'],
    show: 'Show',
    // F46
    unknown:
      'The server did not say whether agents are stopped. Check your connection, then try again.',
    startUnsure:
      'The server did not confirm the start, so this team may be working. Check your connection, then try again.',
    notStarted: 'This team did not start. Check your connection, then try again.',
    lost: 'Connection lost while stopping',
    lostText: (stopped: string, of: string, last: string) =>
      `${stopped} of ${of} agents confirmed. The stop is in force on the server, so the last ${last === '1' ? 'one stops the moment it reports' : `${last} stop the moment they report`} in. Nothing can be started from here until the connection is back.`,
    // F46: the server did not say that it got the stop.
    notConfirmed: 'The stop is not confirmed',
    hide: 'Hide this',
    unsure:
      'The server did not confirm the stop, so agents may still be working. Check your connection, then try again.',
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
    checkConnection: 'Check your connection, then try again.',
    tryLater: 'Try again in a few minutes.',
    /** Without the promise that answers are sent later (F21). */
    knownAt: (time: string) => `Showing what we knew at ${time}.`,
  },
} as const;
