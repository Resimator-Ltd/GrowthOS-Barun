# Product rules

Each rule is a statement the build can test. A rule beats a frame when they disagree. Every
rule gets at least one automated test, and the test carries the rule's id in its name
(`r01_money_always_waits_for_owner`). `just check` lists any rule without a test once the
rule's phase has shipped.

"Source" says where the rule comes from: the brief (`docs/product/design-brief.md`), the design
system (`design/design-system/README.md`), a handoff note in `design/journeys/`, or a decision
the owner made during design.

## The owner's yes

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-01 | Money, publishing, messages to real people and live trades always wait for the owner, whatever the agent's permission level. The one exception is a move of money that a rule under R-05 covers. | Brief, F9 | Table-driven test of the gate policy: for every permission level and every action of these four classes the decision is "ask the owner", unless a rule under R-05 covers it. |
| R-02 | An agent has one of four permission levels, always shown in words: Suggest, Ask, Act and report, Act. | Brief | Policy test per level. The API returns the word, never a number. |
| R-03 | No agent signs up for a service, pays, or accepts terms. A yes to a service only opens the service's own sign-in page. Agreements are accepted by the owner on the other party's page. | Brief, journeys "New services" and "Listings" | No connector exposes sign-up, pay or accept-terms. A compile-fail test proves there is no such method to call. |
| R-04 | A side effect can run only with an approval made by the gate. There is no other path. | Decision D3 | Compile-fail test: a connector's side-effecting method cannot be called without an `Approved` value. Runtime test: the audit log has one approval for every executed action. |
| R-05 | "Always do this" is offered only for repeats. For money it covers only moving it inside a budget the owner has already approved, up to the amount shown. Raising a budget or paying someone new always waits. It is never offered for publishing, messages or trades, and never on the private side. | Journey "One question", brief round 9, F9 | Policy test: a standing rule for anything else in these classes is refused, and a move one cent over the amount shown asks the owner. |
| R-06 | A question shows the recommendation, why, the cost, what happens with no answer, and by when. | Brief | API schema test: these fields are required. A question without them cannot be created. |
| R-07 | An expired question does what its "with no answer" line said, and says so. | Brief, journey "Inbox" | Clock-driven test: at `expiresAt` the stated default runs, or nothing runs when the default is "nothing". |
| R-08 | An answer can be undone for 10 minutes. Dropping a business and deleting a memory can be undone for 7 days. | Journeys "Inbox", "Keep or drop", "Memory" | Clock-driven tests at the edge of each window. An undo after the window is refused with a plain reason. |
| R-09 | The emergency stop makes the server refuse every agent action from that moment. It holds when the page loses its connection. Teams start again one at a time. | Journey "Settings and the emergency stop" | Integration test: after the stop, every queued and new action is refused. The test never talks to a browser. |
| R-10 | Auditors (Guard, Checker, Security reviewer) report to the owner, not to the managers. | Brief | A manager cannot change, pause or read past an auditor. Authorisation test. |

## The private side

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-11 | Every reply, post and video on the private side needs its own yes. A yes never becomes a standing rule. | Brief round 9 | Policy test: no standing rule can be stored for a private action. |
| R-12 | Nothing from the private side appears in Overview, the business lists, the key numbers or the morning call. Only its count shows in the menu. | Brief, design system | The business module's database role has no rights on the private schema. A test connects as that role and is refused. |
| R-13 | Only the owner sees the private side, including when other people are invited later. | Brief | Authorisation test with a second, non-owner member. |
| R-14 | Nothing from the private side is stored in Memory. | Journey "Memory" | Test: an answer given on the private side writes no memory row. |

## Proof and honesty

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-15 | A task cannot be done without proof: a link, a number or a picture. The API refuses "done" without it. | Brief, journey "One task" | API test: marking done with no proof returns an error. |
| R-16 | An agent that does not know says so and offers a way to find out. It never invents a number. Every number names its source and time. | Journey "Ask an agent" | Schema test: an answer with a number and no source is rejected before it is shown. |
| R-17 | Every figure that comes from a tool carries `updatedAt`. Older than 15 minutes, the screen says "Showing what we knew at HH:MM". | Brief, journey "Overview" | API schema test and a screen test with a stale fixture. |
| R-18 | Every claim in a message, post, ad, article or listing is on the business's evidence list. A draft with a claim that is not on the list cannot be approved. | Journeys "The plan to win customers", "Trials", "Listings" | Test: the approve action is refused, and the screen offers "Take the claim out" and "Add the proof" instead. |

## Secrets and data

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-19 | No key, token or password is ever in a response, a log or a screen. A key goes up once, is tested, is stored encrypted, and never comes back. | Brief, journey "Costs and access" | Canary test: a known fake secret is stored, every endpoint is called, and the canary appears in no response and no log line. |
| R-20 | Personal data stays in the EU, where Norway, Iceland, Liechtenstein and Switzerland count as in it (F24). A model hosted outside is never used or suggested for a task with personal data. The server refuses it. | Journeys "Models", "Hire an agent" | Policy test in the model router. |
| R-21 | The decision model runs in Europe for European data and in the US for a business that sells in the US. | Owner, 26 December 2026 | Router test per business region. |
| R-22 | An agent reaches only the services named for it. | Journey "New services" | Authorisation test at the connector boundary. |
| R-23 | Customers are shown by role and place in examples. Real customer names or faces are not shown without asking the owner first. | Design system | Seed data test. No screen in phases 0 to 3 shows a real customer's name. |
| R-24 | Personal and company accounts are never mixed. | Brief round 6 | Trading and finance tests keep two ledgers that cannot post to each other. |

## Money

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-25 | Money is stored as whole cents with a currency, never as a floating-point number. It is written €4,750 and −€870, with a real minus sign. | Brief | Unit tests of the money type and its formatter. |
| R-26 | A budget warns at 80% and stops at 100%. A manager may move up to 10% between teams and reports it. | Brief round 6 | Policy tests at 79, 80, 99 and 100%. |
| R-27 | A new service starts as a 14-day trial for the agents named in the request. The owner decides again at the end. No answer in 7 days removes it. | Journey "New services" | Clock-driven test. |
| R-28 | Trading says "paper" or "real money" on every trading screen. Live trading is off until the owner turns it on in two steps. Limits: 10% of the book in one trade, −2% in a day, −15% in all. The stop button always works. | Owner, 26 December 2026. Replaces "paper money only" in the brief. | Policy tests for each limit. A screen test that every trading route shows the mode. |
| R-29 | Video limits, per video and per month, are set by the owner and do not depend on any other budget. | Owner, 26 December 2026 | Settings test. |

## Growth

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-30 | Until product-market fit is proven for a business, paid ads keep their cap and a new campaign starts at €5 a day. Raising either waits for the owner. | Journey "Product-market fit" | Policy test on the fit state. |
| R-31 | "Do not contact" is kept for good. A person who asked to be removed is never written to again by any channel. | Brief round 5 | Test: every sending connector checks the list. A contact on it makes the send fail closed. |
| R-32 | Reviews: every customer is invited or none is. Nothing is offered in return. | Journey "Communities, reviews and a launch" | Policy test: a partial invite is refused. |
| R-33 | Validation informs and never blocks building. | Brief round 4 | Stage test: building can start while validation is behind. |
| R-34 | A trial or account message is approved once per text. A changed text waits for the owner again. Confirmed by the owner on 26 December 2026 (Q9). | Journey "What a trial user is sent" | Approval is bound to a hash of the text and the audience rule. |

## Screens and words

| Id | Rule | Source | How it is tested |
| --- | --- | --- | --- |
| R-35 | Pink means the owner's turn and nothing else. One brand button per view. | Brief, design system | Lint over rendered screens: the `turn` token appears only in the components the design system lists. |
| R-36 | Health is a shape and a word: circle Good, triangle Watch, square Act. Never colour alone. | Brief | Component test. |
| R-37 | Plain English, short sentences, sentence case. No exclamation marks, no emoji. Say business, industry, agent, question, suggestion, plan, goal. Do not say realm, planet, galaxy, bot, assistant, prompt, insight, workflow, pipeline, node. Times are 09:00. Dates are Friday 25 December. | Brief | Lint over the message catalogue. One exception is in the brief itself: the role name "Mail assistant". |
| R-38 | A button is named by its outcome. A destructive dialog offers a "keep" button, never "Cancel". | Design system, copy review of 26 December | Lint over the message catalogue: no button is "OK", "Submit", "Yes" alone or "Cancel" in a destructive dialog. |
| R-39 | All text meets 4.5 to 1 contrast. Touch targets are at least 44 px. Everything works by keyboard and with motion reduced. Every place in the city is also a row in a list. | Brief | Automated accessibility check in the end-to-end tests. |
| R-40 | The menu is fixed. Ask the owner before adding a menu item, a colour, a health word, a stage or an agent state. | Brief, design system | Review rule. The menu is one constant with a test that pins it. |

## Decisions made after the brief

These came from the owner during design and replace what the brief says.

- Phone frames are dropped for now. The desktop product and its core come first (26 December).
- Trading shows real money as well as paper, with the limits in R-28 (26 December).
- Each agent can have a model per task, chosen by the owner or recommended. A task that is a
  decision can pair a language model that researches with a decision model that decides
  (R-21). The decision model is a different class of model, such as Jev from TypeSafe.
- The R&D lab is the one that recommends new third-party services, with its reason shown.
- Growth in each business is led by its manager. There is no separate Growth lead.
- The Growth tab is the most important part of a business, and was rebuilt in depth.
- A performance index exists for every agent, with suggestions to improve it.
- All 25 system additions are approved (26 December).
- The first release is phases 0 to 4 of the roadmap (26 December, Q1).
- Trading is built on paper first. Real money comes last (26 December, Q11).
- Sign-in gives the same answer for every address. The line on the "Check your email" screen
  is: "If this address can sign in, a link is on its way. It works for 15 minutes, once." The
  error at the field, for text that is not an email address, is: "This is not an email
  address. Check the spelling." (26 December, Q10).
- The words of the sign-in link, its email and its errors are in F20 of
  `docs/decisions-to-confirm.md` (27 December).
- The "Connection lost" banner never promises to send answers later (27 December, F21).
- The logo is the galaxy, from design system version `1798307564-7fa1` (26 December, Q8).
- The repository is public for now (26 December, Q5).
- "Always do this" may cover moving money inside a budget the owner has already approved, up to
  the amount shown (28 December, F9).
