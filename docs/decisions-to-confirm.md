# Decisions to confirm

Seventeen questions, asked once, before any code is written. **All seventeen are answered**
(26 December 2026). Sixteen are settled. One, the host (Q4), is deliberately left open and
blocks only step 0.8. Nothing answered here is asked again during the build.

When Claude Code finds a conflict or a gap later, it adds it at the bottom, under "Found
during the build", and stops that step.

## Assumptions, confirmed

The owner confirmed all five on 26 December 2026. They are settled and are not asked again.

1. You are the only user. Nobody else signs in during phases 0 to 4.
2. Web only, desktop first. No phone layout until it is designed.
3. The design is the specification. A screen or state that is not drawn is not built.
4. The example data in the frames (seven businesses, 46 agents, the money figures) is invented
   and is used only for development and tests.
5. The words in the frames are final unless a rule in `docs/product/rules.md` says otherwise.

## Scope and order

**Q1. Is the first release phases 0 to 4, in the order of `plans/roadmap.md`?**
Recommendation: yes. That gives sign-in, the owner's yes, real agents on real models, safe
keys, and one business that can write to one real person. Everything after it is planned when
it is reached.
Out of scope for the first release: ideas to business, money and trading, calls, the private
side, most of Growth, the phone.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q11. Is trading built on paper first, with real money last and behind three locks?**
Recommendation: yes. A build flag, a server setting and your two-step switch all stay off
until phase 6 is finished and you have watched paper trading for a period you choose.
**Answer: yes, paper first.** Confirmed by the owner on 26 December 2026.

**Q16. Are these left out until they are designed: the phone layout, referral offers, price
tests, and screens for inviting other people?**
Recommendation: yes.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

## Architecture

**Q2. One Rust program, one Postgres that is also the job queue and the event log, and our
own agent loop instead of an agent framework? (D1, D2, D9)**
Recommendation: yes. One user and one developer: the hard part is correct approvals, not
load. It can be split later, module by module.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q3. Is the owner's yes enforced by the compiler, so that code which sends, pays, posts or
trades without an approval does not build? (D3)**
Recommendation: yes. It costs a little extra code in every connector and removes the failure
you disliked most in the earlier tool.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q14. One owner now, with a workspace id on every table for later, and the private side in
its own database schema with its own access? (D7, D8)**
Recommendation: yes.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q15. English only for now, with every word in one catalogue so a second language is a new
file later? (D11)**
Recommendation: yes. The language choice in Settings shows English only until then.
**Answer: yes, English only.** Confirmed by the owner on 26 December 2026.

**Q8. Use the design system's shipped bundle as it is, and build the 25 approved additions in
the app? (D6)**
Recommendation: yes, with step 0.4 as the proof. If the bundle will not load in the app or in
tests, the fallback needs you to share the component source from the design system.
**Answer: yes, with the new logo.** The design system has a new logo, the galaxy. The export in `design/design-system/` is version `1798307564-7fa1`, which has it, and every screenshot was made again with it. Confirmed by the owner on 26 December 2026.

## Things only you can provide

**Q4. Host it with UpCloud in Helsinki, with their managed Postgres?**
Recommendation: yes, to be confirmed against their current prices. It is a Finnish provider,
its managed Postgres has Helsinki locations and point-in-time recovery, and it keeps the data
in the EU (R-20). Say another provider if you already have an account elsewhere. You create
the account. Claude Code never signs up or pays.
**Answer: not decided yet.** The owner names the host later. It may be UpCloud or another provider. Nothing before step 0.8 depends on it. Confirmed by the owner on 26 December 2026.

**Q5. A new private repository named `growth-os` under your GitHub organisation?**
Recommendation: yes. You then protect `main` in its settings: no direct push, checks
required.
**Answer: yes, and public for now.** The owner's reason: GitHub's hosted runners are free for a public repository. What that changes is in `docs/quality/ci-cd.md` under "A public repository". Confirmed by the owner on 26 December 2026.

**Q6. Start with model keys for the providers you already pay for, and leave "sign in with a
ChatGPT plan" for later?**
Recommendation: yes. Key access works today. The plan sign-in needs OpenAI to approve Growth
OS as an app first. One provider with EU hosting is needed before any agent handles personal
data (R-20): name it when phase 2 is planned.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q7. Choose the mail service at step 0.5, from ones with EU sending, an API and signed
webhooks?**
Recommendation: yes, unless you already use one, then name it. Phase 0 only needs it for the
sign-in link. Phase 4 needs it for real messages.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q13. Build the map as a list first, and add the 3D city when you provide the prototype's
source?**
Recommendation: yes. Every place in the city is also a route (R-39), so nothing is lost. The
prototype is not in this handover.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

**Q17. Will you arrange API access to TypeSafe's Jev for a spike before phase 4?**
Recommendation: yes. The design assumes a decision model that returns a choice and how sure
it is, in the EU and in the US (R-21). Its real API shape, regions, price and limits are
unknown here, and the task-level design depends on them.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

## Product rules still open

**Q9. May a trial or account message that you approved once be sent to each new person
without asking again, as long as its text has not changed? (R-34)**
Recommendation: yes. The brief says messages to real people always wait for you, and this
keeps to it per text: any change to the wording comes back to you. Asking per person would
mean a question for every sign-up. This was asked on 26 December and is not answered.
**Answer: yes.** R-34 is confirmed. Confirmed by the owner on 26 December 2026.

**Q10. Should sign-in give the same answer for every address, instead of an error for an
unknown one?**
Recommendation: yes. The frame `R8-SignIn-Wrong` says "We do not know this address", which
tells a stranger which address is yours. With a yes, every address gets the "Check your email"
screen, and its line changes from "We sent a sign-in link to…" to: "If this address can sign
in, a link is on its way. It works for 15 minutes, once." The error at the field stays for an
address that is not an email address, with the words: "This is not an email address. Check the
spelling." Both lines are new copy and need your yes.
**Answer: yes.** Both new lines are approved. Confirmed by the owner on 26 December 2026.

**Q12. Will you take advice before two moments: storing the first real contact, and turning
on real-money trading?**
Recommendation: yes. The first is about personal data and the rules for unsolicited business
email in each country you sell to. The second is about what company money may be traded. The
build provides the mechanisms. It cannot tell you what is allowed.
**Answer: yes.** Confirmed by the owner on 26 December 2026.

## Found during the build

Found on 27 December 2026, when the phase 0 plan was checked against the design and the current
versions of its packages.

**F1. One branch and one pull request per step, pushed by Claude Code?**
**Answer: yes.** Confirmed by the owner on 27 December 2026. The same day the owner asked
for a coordinator to review and merge without his input. How that works, and where it still stops
for him, is in `CLAUDE.md` under "Work runs without the owner".

**F2. Can passkeys wait until Settings is built in phase 1?**
No frame shows how a passkey is added. A passkey also belongs to one web address, and the host
is not chosen (Q4).
**Answer: yes.** "Use a passkey" stays hidden on the sign-in screen until then. The addition to
Settings needs the owner's yes before it is built. Confirmed by the owner on 27 December 2026.

**F3. What does the menu show in phase 0?**
R-40 says the menu is fixed. The plan said to show only the routes that are built.
**Answer: the whole menu.** Confirmed by the owner on 27 December 2026. It replaces the plan's
earlier choice.

**F4. The package changes?**
TypeScript 5.9 instead of 7, because `openapi-typescript` and `typescript-eslint` do not support
7 yet. Added: `jsdom`, `@testing-library/dom`, `@vitejs/plugin-react`, `typescript-eslint`,
`openapi-fetch`, `utoipa-axum`, `@types/react` and `@types/react-dom` (version 18).
**Answer: yes.** Confirmed by the owner on 27 December 2026.

**F5. What does a menu item show when its screen is not built yet?** Needed before step 0.7.
This follows from F3. No frame shows it, so these are new words.
Recommendation: the page keeps its title and shows the design system's `EmptyState` with
"Not built yet" and "This page comes in a later phase."
**Answer: yes, as recommended.** Confirmed by the owner on 27 December 2026.

**F6. Does `main` need an approving review?** Needed before step 0.6.
GitHub does not let the author of a pull request approve it. If pull requests are opened under
the owner's account, one required review would block every merge.
Recommendation: require a pull request and green checks, and no approving review. The owner
still reads and merges each one.
**Answer: yes, as recommended.** Confirmed by the owner on 27 December 2026. Later the same day
the owner handed the reading and merging to a coordinator (F1).

**F7. `R1-Overview-FirstDay` shows two brand buttons.** Needed before step 1.10.
R-35 allows one per view, and a rule beats a frame.
Recommendation: "Look for ideas" stays the brand button and "Open the calendar" becomes quiet.
**Answer: yes, as recommended.** Confirmed by the owner on 27 December 2026.

**F8. Does working without the owner change what needs his yes?**
F1 lets a coordinator merge. `CLAUDE.md` under "Boundaries" and `docs/quality/security.md` under
"Ask first" list what always needs the owner, and the shorter list under "Work runs without the
owner" leaves some of it out.
**Answer: no.** All three lists apply, and the stricter one wins. New words wait for the owner
before the merge, because he no longer reads each pull request.

**F9. May "Always do this" cover money below a limit?** Needed before step 1.1.
R-01 says money always waits. R-05 refuses a standing rule only for money "above the limit". The
frame `R1-Question` offers one for moving up to €150 a month between ad channels. Step 1.1 refuses
it for all money.
Recommendation: allow it only for moving money inside a budget the owner has already approved, up
to the amount shown. Anything that raises a budget or pays someone new always waits.
**Answer: yes, as recommended.** Confirmed by the owner on 28 December 2026. R-01 and R-05 now say
this.

**F10. May the frontend use `prettier`?** Needed before step 0.1 is merged.
Step 0.1 asks for a format check on both sides, and the approved list names no formatter for
TypeScript. `prettier` is the usual one: MIT licence, no dependencies of its own, used only while
developing and never sent to the browser.
Recommendation: yes.
**Answer: yes.** Confirmed by the owner on 27 December 2026.

Found on 28 December 2026, when the phase 1 plan was checked against the rules and the frames.
F20 and F21 came from another step and are settled. On 28 December 2026 the owner said "Just
continue the phases and don't stop work." That settles F11. For the others marked "working
choice", the build follows the recommendation, the stricter reading wherever there was one, and
the owner can still change it. A working choice is not the owner's answer: the owner has not
confirmed it. No new words are shown until the owner approves them. F19 can wait for phase 6.

**F11. May phase 1 start before staging exists?**
The roadmap says a phase starts when the one before it is done. Phase 0 ends with staging (step
0.8), which needs a host, and the owner said on 28 December 2026 that the host can wait. Nothing
in phase 1 needs a host: it runs on this machine and in CI.
Recommendation: yes. Phase 1 starts after step 0.7. Step 0.8 stays open and is done before the
first real agent works (step 2.9).
**Answer: yes** to starting phase 1. The owner said on 28 December 2026 to continue the phases
without stopping. Every other stop in `CLAUDE.md` still applies. Finishing step 0.8 before step
2.9 is a working choice.

**F12. When does an approved action run?**
R-08 gives 10 minutes to undo an answer. If a payment runs the moment the owner says yes, there
is nothing left to undo. In `R1-Question-Answered` the work starts 45 minutes later, at 11:00.
Recommendation: an action that cannot be taken back waits until the 10 minutes are over. One that
can be taken back runs at once, and undo reverses it. Pressing Undo is the owner's yes to that
reversal and to nothing else.
**Answer: open.** Working choice: as recommended.

**F13. How long does a yes last if the action has not run?**
The plan proposed: until the question's deadline. That fails when the owner answers one minute
before the deadline, because F12 then holds the action past it.
Recommendation: 24 hours after the yes, or after the start time the question named. Then it is
asked again.
**Answer: open.** Working choice: as recommended.

**F14. May a question have no deadline?**
R-06 says a question shows "by when", and R-07 is about what happens then. `R1-Question-Next`
shows "No deadline", and `R1-Inbox` lists such questions first.
Recommendation: yes. The question says "No deadline" in those words, and nothing runs by itself.
**Answer: open.** Working choice: as recommended.

**F15. What happens to waiting questions while everything is stopped?**
R-09 refuses every agent action after a stop. R-07 says a question past its deadline does what its
"with no answer" line said. No frame shows a deadline that passes during a stop.
Recommendation: the question stays open and nothing runs. An action that was approved but had not
run is refused, and is asked again after its team starts. A question whose deadline passed during the
stop is then asked again too, with as much time as before, because the owner could not say yes to it. A
rule that came with a yes ends when that yes is asked again within its ten minutes for undo.
Undo still takes an answer back, but
reversing something that already ran waits until its team starts.
**Answer: open.** Working choice: as recommended.

**F16. What do the parts show that phase 1 does not build?**
`R1-Question` has "Ask Clara" and an "Ask before you answer" box, which need a model (phase 2).
`R8-Settings` has Alerts to a phone, the morning call (phase 8) and live trading (phase 6). F5
covers whole pages, not parts of a page. The header of the page names alerts and the call time.
Recommendation: leave each part out until it works, so that no switch or button does nothing.
Links to pages that are not built show the words of F5. New words for the header, which need the
owner's yes: "Day or night, language, and one button that stops all agents." Until then the
header shows the title only.
**Answer: open.** Working choice: as recommended. Asking before you answer came with step 2.11 (F67).

**F17. The line under "You said yes" asks for something the screen cannot do.**
`R1-Question-Answered` says "This answer counts once. Tick "Always do this" to make it a rule."
There is no box to tick on that screen.
Recommendation: when the box was not ticked, show only "This answer counts once.", the words of
`R1-Question-Kept`. When it was ticked no frame has words. New words, which need the owner's yes:
"This is now a rule. You can change it in Memory." Until then that place stays empty.
**Answer: used as recommended**, by F37. Because a rule cannot be changed, only taken back (F33), the words are
"This is now a rule. You can take it back in Memory."

**F18. May passkeys leave phase 1?**
F2 moved them to phase 1, with Settings. No frame shows how one is added, and a passkey belongs to
one web address, which waits for the host (Q4).
Recommendation: yes. They wait until the host is chosen and the screen is drawn. The sign-in link
by email stays the only way in, and "Use a passkey" stays hidden.
**Answer: open.** Working choice: as recommended.

**F19. May a manager move 10% of a budget between teams without asking?** Needed before phase 6.
R-26 allows it and only asks for a report. R-01 and R-05, as changed by F9, allow moving money
without asking only when the owner has said "Always do this".
Recommendation: a manager may do it only after the owner has turned it on with "Always do this".
**Answer: open.**

**F20. How do the sign-in link and its failures look and behave?** Needed before step 0.5.
Found on 27 December 2026, when the frames of steps 0.5 and 0.7 were compared with the plan and
the rules. No frame shows what the emailed link opens, a link that no longer works, the email
itself, or the two errors in point 4. `R8-SignIn-Sent` has an "Open the city" button, which cannot
work before the link is used.
Recommendation:

1. The link opens a small card in the look of `R8-SignIn`, with the title "Sign in" and the
   button "Open the city", and no email field. Pressing the button uses the link. Opening the page
   does not, so an email scanner that only opens the link cannot use it up. "Check your email"
   loses its "Open the city" button.
2. An expired or used link shows the same card with the title "This link no longer works", the
   line "A link works for 15 minutes, once.", the email field and the button "Send me a sign-in
   link".
3. The email has the subject "Your Growth OS sign-in link" and the text "Open this link to sign in
   to Growth OS. It works for 15 minutes, once. If you did not ask for it, ignore this email."
4. Too many tries: "Too many tries. Wait a few minutes, then try again." No answer from the
   server: "The link was not sent. Check your connection, then try again." Both are the same for
   every address (Q10).
5. A session lasts 30 days from the last visit. After that the normal sign-in screen shows.
6. The sign-in screens always use the day look. No night frame exists.

**Answer: yes, as recommended.** Confirmed by the owner on 27 December 2026.

**F21. What does the shell do where the frames are silent or say too much?** Needed before step
0.7.
Sign out is drawn only in Settings, which step 1.9 builds. No frame shows an unknown web address.
The "Connection lost" banner in `R1-Overview-Offline` promises "Answers you give now are sent when
the connection is back", while `R1-Question-Failed` says an answer was not saved and offers "Send
again". `R8-Settings` says the stop is reachable with Ctrl K, and the command menu comes in
phase 2.
Recommendation:

1. Sign out waits for Settings in step 1.9.
2. An unknown web address opens Overview.
3. The banner leaves out the sentence about answers in the shell, which has no answers yet, and
   it is dropped for good before the inbox is built (step 1.7). An answer that was not saved
   follows `R1-Question-Failed`, because a yes that arrives late could be out of date.
4. Settings hides the Ctrl K line until the command menu exists.

**Answer: yes, as recommended.** Confirmed by the owner on 27 December 2026.

**F22. How long does Undo show under "Answered today"?**
`R1-Inbox` shows Undo beside answers from 09:12 and 09:10, with the time at 10:15. R-08 allows 10
minutes, and a rule beats a frame.
Recommendation: Undo shows only while it works. Older answers stay in the list without it.
**Answer: open.** Working choice: as recommended.

**F23. Is "Always do this" offered before the Memory screen exists?**
`R1-Question` says "You can change this in Memory", and Memory is built in phase 2. A rule given
before that could not be changed. `R1-Inbox` also says money waits "whatever an agent may do
alone", which F9 makes slightly wrong once such a rule exists.
Recommendation: build it in phase 1 and show it with example data only. Offer it for real when
Memory is built, and settle the words in `R1-Inbox` then.
**Answer: used as recommended.** The Memory screen is built, so the offer counts for real (F62).

Found on 28 December 2026, when the phase 2 plan was drafted. All ten wait for the owner. None of
them blocks phase 1.

**F24. Which model provider, with which monthly limit, and where does its key live until phase 3?**
Needed before step 2.0. The secret vault is built in phase 3, and phase 2 needs one real model.
Recommendation: one provider that runs its models in the EU, because agents may handle personal
data later (Q6, R-20). The frames use Mistral. Its current region, terms and prices are checked at
the step. The owner makes the account, sets a monthly limit there, and puts the key in the
server's settings. The key moves to the vault in phase 3 and is never sent in a message. If the
spike (step 2.0) runs before there is a server, the owner puts a separate key with a small limit
in the secret settings of the machine that runs it, and deletes that key afterwards.

Read on 30 December 2026 in Mistral's documentation
([places](https://docs.mistral.ai/inference/regional-inference),
[limits](https://docs.mistral.ai/admin/billing-usage/limits),
[prices](https://docs.mistral.ai/inference/pricing)), and not tried yet:

- The address `https://api.eu.mistral.ai` works in data centers of the EU **and of EFTA**, which is
  Switzerland, Norway, Iceland and Liechtenstein, and costs 10% more. The account, its keys, the
  bills and the usage numbers may be kept elsewhere. The usual address promises no place at all, so
  Growth OS uses only this one. R-20 speaks of the EU, so the yes to this provider has to include
  EFTA.
- This address serves only the models that run there. The only kind of tool is an agent's own ones,
  which is all that step 2.4 needs.
- A limit can be set for one key. When it is reached, the provider refuses every further call.
  Whoever sets the limit chooses who gets an email at 90% and at 100%.
- A million tokens in and out cost 0.15 and 0.60 dollars with Mistral Small 4, and 0.70 and 2.10
  dollars with Mistral Large 4, before the 10%.
- Whether Mistral trains on what is sent through a paid key is not on these pages. It is a
  setting in the account, which Growth OS cannot see. The dialogs for a key of Mistral ask the owner to turn it off first (F83, point 4).

**Answer: none is chosen in advance,** by the owner on 30 December 2026, asked whether to go with Mistral: "No, I think this
should be the selection choice for me in settings or somewhere. I can choose Mistral or any other."

How we read it, not confirmed by the owner:

1. The choice is what `R7-Access-Provider` draws: Settings, "Costs and access", "Add a model provider", with the provider,
   its key and its limit a month. The key goes straight into the vault and never into the server's settings.
2. No step waits for a choice any more. The account, its terms and its key stay with the owner.
3. **An adapter is built before anybody can try it,** because the key is entered on the page that needs the adapter. The rule is the
   other way round: a spike first, and tests with recorded real answers (the skill `growthos-connector`, `plans/roadmap.md`). Until
   the owner connects a provider, its tests use the examples in the provider's own documentation, with the address and the date. The step
   counts as built and not tried, and is not done before step 2.0 has tried it and recorded real answers take their place.

**Still open: does a provider that runs in the EU and in EFTA count as "in the EU" for R-20?** It is about Mistral. Recommendation: yes.
The GDPR also applies in Norway, Iceland and Liechtenstein
([EFTA](https://www.efta.int/media-resources/news/general-data-protection-regulation-gdpr-entered-force-eea)), and the EU
recognises the protection in Switzerland as adequate
([European Commission](https://commission.europa.eu/law/law-topic/data-protection/international-dimension-data-protection/adequacy-decisions_en)).
Both were looked up on 30 December 2026. This is no legal advice (Q12).
**Answer: "Yes, EU jurisdiction",** by the owner on 30 December 2026, asked whether Norway, Iceland, Liechtenstein and Switzerland may count as in the
EU for personal data. R-20 says it now. A provider that runs anywhere else, or that promises no place, still counts as outside.

**F25. How do the first business and its agents get into Growth OS?** Needed before step 2.9.
Businesses start in the idea factory (phase 5), and agents through the hiring form, which the
roadmap does not place in a phase. No frame adds a business that already exists.
Recommendation: a file with the business, its team and its agents, read by the owner and entered
once by a command on the server. The hiring form and the performance pages are built in phase 3.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F26. What may the first agents read?** Needed before step 2.4.
Recommendation: Growth OS's own records, and public web pages at addresses the owner lists for each
business. Nothing behind a sign-in. This adds one function that reads from the web and one table,
`agent_tools`, for what each agent may use.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F27. What do an industry and a business look like without the 3D scene?** Needed before step 2.14.
`R2-Industry` and the `R2-Biz-Now` frames float their panels over the city and the room, which wait
for the prototype (Q13). No frame shows them without a scene.
Recommendation: the owner has the pages drawn without the scene. Until then the map is a list, a
business opens on "Plan and results", and steps 2.14 (industry) and 2.15 wait.
**Answer: yes, as recommended**, by the owner on 29 December 2026.
The owner had nine frames drawn without the scene on 30 December 2026. Their names end in `-Plain`, and both pages are built
from them. The frames with the scene stay for the 3D city.

**F28. What happens to figures whose source is not connected?** Needed before step 2.19.
`R1-Overview` shows money in and out, revenue for each agent, best and worst, and keep or drop. The
money comes from Stripe (phase 6) and the talks with buyers from phases 4 and 5. The roadmap puts
keep or drop in phase 2.
Recommendation: leave each section out until its source is connected. Keep or drop and "All key
numbers" move to the phase that connects them.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F29. What is the first real task?** Needed before step 2.9.
Recommendation: an agent reads the public pages of the first business and lists what is broken or
out of date, such as dead links and old dates. It only reads, and its proof is a number and links
the owner can open.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F30. Which parts of the built screens wait?** Needed before step 2.7.
Recommendation: as in F16, a part is left out until it works. That covers call buttons (phase 8),
the team index and "Performance" (phase 3), testing a model on past work and the suggested changes
(phase 3, when there is past work), decision models (after the spike of Q17), and adding a file or
a voice note to Memory (phase 3).
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F31. May phase 2 add `reqwest`, `schemars`, `jsonschema` and `scraper`?** Needed before step 2.4.
They call the provider, describe and check a tool's arguments, and read a web page. Their licences
are MIT, Apache 2.0 or ISC (crates.io, 28 December 2026).
Recommendation: yes. Each still passes the intake checklist in `docs/quality/security.md`.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F32. May phase 2 add the tables the design needs and the data model lacks?** Needed before step
2.3. `R2-Biz-Plan` shows a goal, a plan, wins and misses. `R2-Biz-FocusSet` has a focus that can be
undone. An answer can become a task. No table holds these. `providers` and `models` are planned for
phase 3, and the router needs them, without a key, to know where a model runs.
Recommendation: yes. `goals`, `results`, `focuses` and `answers` belong to `runtime`. `providers` and
`models` belong to `connect` and are created early.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F33. How does the owner see and take back a rule given with "Always do this"?** Needed before
step 2.13. The notes say such answers are kept in Memory. `R7-Memory` shows answers the owner gave
under "About you", but no example of a rule about money.
Recommendation: the rule is a row under "About you", and Delete takes it back at once. Its amount
cannot be corrected there: a different amount needs a new yes. Bringing the row back within 7 days
shows it as a note, and the rule itself stays off until the owner gives it again. The line in
`R1-Inbox` becomes "Money, publishing, messages to real people and live trades wait for you, except
money moves you allowed in a rule." These are new words.
**Answer: yes, as recommended**, by the owner on 29 December 2026.

**F34. Which words do the errors of the server use?** Needed before a screen shows one, first in
step 0.5.
Found on 27 December 2026 in step 0.3. Every error carries a title and what to do (R-37), and no
frame has words for these. No screen shows them yet.
Recommendation:

1. Not signed in: "You are not signed in" and "Sign in, then try again."
2. A wrong address: "There is nothing at this address" and "Check the address, then try again."
3. The server failed: "The server could not do this" and "Try again in a few minutes."
4. A request it cannot read: "The server could not read this" and "Load the page again, then try
   again."

**Answer: used as recommended**, by F37.

**F35. Which mail service?** Needed before staging (step 0.8). Q7 asks for EU sending, an API and
signed webhooks.
Compared on 28 December 2026, from the services' own pages:

| | Lettermint | MailerSend | Resend |
| --- | --- | --- | --- |
| Where mail is kept | Amsterdam, with backups in Germany. No company outside the EU handles it | Belgium, and its terms allow moving data to the US | Sent from Ireland, account data in the US |
| Signed webhooks | Yes, with a time | Yes, no time found | Not checked further |
| Free | 300 a month | 500 a month, asks for a card | Not checked further |
| First paid plan | €10 a month for 10,000 | $7 a month for 5,000 | Not checked further |

Scaleway refused to show its pages to the check, so it is not compared.
Recommendation: Lettermint, on the free plan. It is the only one of the three that keeps mail in the
EU, and it takes SMTP, which the program uses. Incoming mail needs the paid plan, in phase 4. Not
found: what its terms say about writing to someone who did not ask for it. Check that before phase 4.
The owner opens the account.
**Answer: open.** On this machine a mail catcher stands in for it.

**F36. What does the page show when the server does not answer at all?** Needed before the sign-in
screens are merged (step 0.5).
Before it shows anything, the page asks the server who is here. When there is no answer, no frame
says what to show. `R1-Overview-Offline` has a banner on a page that is already open, and `R8-SignIn`
needs a server.
Recommendation:

1. The card of `R8-SignIn` over the city, with the title "Connection lost" and the button "Try
   again". Both are words of the banner in `R1-Overview-Offline`.
2. When "Open the city" gets no answer, or an answer that is a failure of the server, the card says
   "Connection lost" under the button, and the button can be pressed again.

**Answer: yes, as recommended.** Confirmed by the owner on 28 December 2026, after seeing it.

**F37. Which gaps in the design are filled without asking?**
Asked for by the owner on 28 December 2026, about F36: "It looks already sensible, and there is no
point to wait for my YES."
**Answer:** a small gap with a sensible answer is filled, and the owner is told afterwards. That is a
missing state, or a few plain words that follow R-37 and R-38, made from the components and words
the design already has. It is written down here, shown in the pull request, and easy to change
later. This replaces the sentence in F8 that new words wait for the owner. The rest of F8 stays:
money, accounts, terms, keys, a host, new screens, packages outside the plan, product rules and the
policy of the owner gate still need his yes.

By this answer the words in F34 are used as recommended.

**F39. Where does the inbox differ from its frames?** Built in step 1.7, filled in by F37.

1. `R1-Inbox-Error` says "Nothing yet." under "Answered today", names six rules, and offers a copy
   saved at 10:12 on Overview. When nothing loaded, the page knows none of that, so it leaves these
   parts out.
2. "See the task" beside an expired question waits for the tasks in phase 2 (F16).
3. A filter with no question in it is not shown, as in `R1-Inbox-Empty`.
4. An answer that did not arrive uses the words of `R1-Question-Failed` in the row, without "Nothing
   was spent", which the page cannot know.
5. Two notes follow the one about money: "1 of 4 questions is about access." and "1 of 4 questions is
   about starts and stops."
6. New words, for an Undo that fails: "Your answer was not taken back" and "It still counts."
7. Undo shows for ten minutes and not longer (F22), and its button is 44 px high (R-39).
8. After an answer the keyboard goes to the row and not to the Undo in it. Whoever holds Enter down a
   moment too long would otherwise take the answer back at once.
9. Two questions of one business each have its name above them. No frame shows two.

**Answer: used**, by F37.

**F40. Where does the page of one question differ from its frames?** Built in step 1.8, filled in by F37.

1. The chart under "Proof", "See the 6 customers" and a second sentence under "With no answer" have no
   data in the handoff notes or in the gate's tables. They are left out until an agent can send them.
2. "Ask Clara", "Ask John for another price" and "Ask before you answer" wait for phase 2 (F16). In place
   of the second one stands the no of the inbox, "Change price".
3. After a yes that became a rule, the line is "This is now a rule. You can take it back in Memory." (F17)
4. The toast after Undo says "Undone. The question is open again.", without what it was about.
5. Every proof has a button of its own. The time is the one of the oldest proof, so that nothing looks
   newer than it is.
6. A question whose time ran out shows the banner of `R1-Inbox-Expired` and takes no answer. An address
   of a question that does not exist opens the inbox, like F21.
7. Without another open question, "Back to Overview" is the blue button.
8. An answer with "Always do this" that did not arrive shows "Details" in the inbox in place of "Send
   again". A rule is made only by a box that can be seen and is ticked at that moment (R-05).

**Answer: used**, by F37.

**F41. Where does Overview differ from its frames in the first slice?** Built in step 1.10, filled in by
F37.

1. The parts of `R1-Overview-FirstDay` show only while there is no business. After that only "Waiting for
   you" is there, until the phases that bring the numbers, the calendar and the agents at work.
2. "Your first day" becomes the date and the time, as in `R1-Overview`, as soon as a question was asked.
3. "Open the calendar" is quiet (F7), and "Ask Victoria" came with step 2.10 (F65).
4. After an answer the next question takes its place, and Undo stands in the toast and in the inbox.
   On every page a second click within half a second and 40 pixels is part of the first one, apart from
   the menu. After the server has moved the questions, an answer counts only half a second later. A double click would otherwise
   answer a question that nobody has read, or take the answer back.
5. "Agents carry on with today's plan" is left out on a first day, when there is no plan. "You answered 5
   questions today" is left out when it was none.
6. While it loads, the page shows the shape of its first slice, and not of the parts that come later.
7. When a part of a page is old or never came, the page says "Connection lost" too, with the time of the
   oldest part, although the server answers other questions.
8. With one question the line is "1 decision, since yesterday". A question of today has its time: "since
   08:40".

**Answer: used**, by F37.

**F43. How many agents and teams does the example have?** Found on 28 December 2026 while loading the
example data. Nothing waits for it. (F38 to F42 are used on branches that are not merged yet.)
The frames do not agree with each other:

- Every frame says 46 agents. The cards of `R7-Chart-All` add up to 47: 17 in the shared teams and 30
  in the businesses.
- `R8-Stopped` has four teams and "Seven more teams". `R7-Chart-All` shows 16, when headquarters and
  the auditors are one team as in `R8-Stopped`.
- Samuel is the one agent of Job photos in `R7-Chart-All`. In `R2-Map-List` he works on Shift swap,
  and Mei checks old phones for Job photos. `R7-Performance` has Mei in Table notes.
- Leo calls customers for Route day in `R2-Biz-Act`. `R7-Performance` has him in Order watch, which is
  not one of the 11 businesses.
- `R2-Map-List` says that three businesses run "in 4 teams" and Table notes "in 3 teams".
  `R7-Chart-All` has one team for each business.
- `R6-Budgets` gives its amounts to "Invoice check, Marketing", "Quote maker, Marketing" and "Late
  payments, Development". `R7-Chart-All` has no such teams.

Recommendation: leave the frames as they are, because the data is invented. A page counts what is
really there. The example data follows `R7-Chart-All`: its 16 teams, and the 36 agents whose name and
team a frame gives, with Samuel in Job photos, Mei in Table notes and Leo in Route day. That makes the
4 and the 2 agents that it says these last two have. Each amount of `R6-Budgets` is the budget of the
whole team of that business. The other agents have no name, and none is invented. Only Clara's
permission is in a frame, Ask, so all have that. All limits are €0, and so is a budget that no frame
names.
**Answer: used as recommended**, by F37.

**F44. What does the inbox say when the words written before an answer are not true?** Found on
28 December 2026 in step 1.6. The agent writes "Ad budget raised to €600. Clara starts at 11:00."
before the owner answers. The frames show no case where that then does not happen. Saying it anyway
would call something done that is not. So the server has these new words, and the page shows them in
the place of the others:

| When | In the list | In full |
| --- | --- | --- |
| It was tried and failed | You said yes, and it did not work | You said yes, and it did not work. It is not tried again by itself. |
| Nobody heard whether it was done | You said yes, and nobody knows if it was done | You said yes, and it was started. Nobody knows if it was done. Check it yourself. |
| The emergency stop came first | Stopped before it started | Everything was stopped before this started. You are asked again when the team starts. |
| It changed before it started | You said yes, and it did not happen | You said yes, and it changed before it started. So it did not happen. |
| An Undo that did not work | It is still done | You said yes before and took it back, but that did not work. It is still done. |

| It was given up before it started | You said yes, and it did not happen | You said yes, and it was given up before it started. So it did not happen. |
| An Undo that is not carried out yet | It is not taken back yet | You said yes before and took it back. It is not taken back yet. |
| An Undo of which nobody heard whether it worked | Nobody knows if it was taken back | You said yes before and took it back. Nobody knows if that worked. Check it yourself. |
| An Undo that did not work | It is still done | You said yes before and took it back, but that did not work. It is still done. |

The last three also stand with the question itself, open or run out, for as long as they are true. And no agent writes
down when something starts: the server says "Clara starts at 11:00.", or "Clara starts on Monday
28 December at 09:00." for another day, with the time at which it really does. After a stop or a late answer, that
is not the time the agent had in mind.
A question that ran out says who asked, and repeats the line the owner was shown: Clara (Ads manager)
asked: "Raise the ad budget from €450 to €600?" With no answer, Clara keeps €450 and asks again on
Monday. `R1-Inbox-Expired` tells what was done, which needs the proof that comes with the tasks in
phase 2.

An answer or an Undo that is refused has a title and an action of its own:

- This question was already answered. Load the page again to see the answer.
- The time for this question ran out. Load the page again to see what happens now.
- This question changed after it was asked. It cannot be answered. The agent has to ask again.
- The agents are stopped. Start the team again in Settings, then answer.
- This question has no answer to undo. Load the page again to see the question.
- This can no longer be undone. An answer can be undone for 10 minutes.
- This is being done right now. Wait a minute, then undo it.
- Nobody knows if this was done. Check it yourself. Growth OS cannot take it back.

- This is being done right now. Wait a minute, then undo it. If you also said "Always do this", that
  has ended.
- Nobody knows if this was done. Check it yourself. Growth OS cannot take it back. If you also said
  "Always do this", that has ended.
- This is done and cannot be taken back. If you also said "Always do this", that has ended.

A business shows its industry, or how far it is when it has none, such as "Validating". `R1-Inbox`
has "In production" for Shift swap, which is in no list of the brief.
**Answer: used as recommended**, by F37.

**F45. What do the example questions say where no frame has the words?** Found on 28 December 2026 in
step 1.6. The four questions of `R1-Inbox` go into the example data. `R1-Question` has every word for
the ad budget, and `R1-Question-Next` nearly every word for the price. The page of the other two is in
no frame, so these words are new. They are only in the invented data, never in the program:

- The price, after "Change price": "Said no to €190 a month". The frames word three things in two ways.
  The example has the words of `R1-Inbox`: "They lose about six hours" and "Change price".
  `R1-Question-Next` has "Buyers lose", "Ask John for another price" and one sentence more about no
  answer.
- "Late supplier orders": the recommendation repeats the question. The cost and the plan are from
  `R4-Idea`. After a yes: "Late supplier orders" starts with 15 talks. You can stop it any day. In few
  words: Said yes to "Late supplier orders". After a no: Said not now to "Late supplier orders". The idea stays scored and nothing starts.
- The price data: the recommendation repeats the question, and so does the plan: "Sign in to the price
  data", by "You". "Nothing. These books hold paper money only." as the cost. After a yes: "You sign in
  to the price data again. New paper trades start after that." In few words: "Said yes to signing in
  again". After a no: "Trading is paused. Open trades keep their stops." In few words: "Trading paused".

The times move to the moment of loading, so the ad budget still has its 1 hour and 45 minutes. Days
inside a sentence, such as "asks again on Monday", stay as in the frames. No service does
what these questions are about, so a yes to one starts nothing. For ten minutes, while it can be undone,
the inbox shows the words of the yes. After that the worker gives it up, and the inbox says that it did
not happen.
**Answer: used as recommended**, by F37.

**F46. What does Settings show where the frames stop?** Found on 28 December 2026 in step 1.9. The
picture is [step-1.9-settings.jpg](evidence/step-1.9-settings.jpg): each frame, then the screen by day
and by night.

- **Left out until it works:** the alerts, the morning call and live trading (F16), the line about
  Ctrl K (F21, there since step 2.20), the counts in the notes of "The company", and the version in "Signed in as". The words
  under the title leave out the alerts and the call time. The list of languages has only English
  (Q15). The five pages of "The company" say "Not built yet".
- **"Follow the sun"** is worked out for Helsinki, as the words under it say. Before, it followed the
  device.
- **Some teams work again, and others do not.** No frame shows that. The banner says "36 of 46 agents
  are stopped" and "Stopped by you at 10:26. Start teams again one by one." The button "Stop all
  agents" then works again. A stop of another day has its day: "Stopped by you on Friday 25 December
  at 10:26."
- **The stop itself gets no answer within 10 seconds.** The frame for a lost connection says that the
  stop is in force, and nobody knows that then. So it says "The stop is not confirmed" and "The server
  did not confirm the stop, so agents may still be working. Check your connection, then try again."
  That stands on every page, also after signing in again and after a reload, as soon as the server says
  who is here. It goes when the server says that every team stands still. "Try again" stops again and
  opens Settings. "Hide this" takes the words away and changes nothing else.
- **A start gets no answer.** The page no longer says that all agents are stopped, and at that team it
  says "The server did not confirm the start, so this team may be working. Check your connection, then
  try again." When the server says that it did not start: "This team did not start. Check your
  connection, then try again."
- **Only an answer of now takes the stop button away.** With an older one the page says "Connection
  lost" and "Showing what we knew at 10:26.", and the button works. The one exception is the frame
  `R8-Stop-Offline`, where the agents were stopping. There the button says "Stop all agents", not "All
  agents are stopped" as in the frame: the banner beside it says 43 of 46.
- **The server never told about the agents:** "Connection lost" and "The server did not say whether
  agents are stopped. Check your connection, then try again."
- **Other new words:** "You are still signed in. Check your connection, then try again." when signing
  out fails. "Stop all agents?" when the page does not know how many there are. "1 agent. Stopped." for a
  small team. "so the last one stops the moment it reports in" when one agent is left. For a screen
  reader each button names its team: "Start again: Invoice check".
- **Every time on a page is the time in Helsinki**, also when the page is opened elsewhere.
- **Small buttons are 44 pixels high**, not 36 (R-39).

**F47. Do live events need a table?** Found on 28 December 2026 in step 1.6. D2 says that events go to
an outbox table. The event only tells a page to ask again, and the page asks for everything when it
opens the stream, so a kept event would never be read. Nothing is lost without the table: when an
event may have been missed, the stream ends and the page asks again.
Recommendation: no table now. Postgres passes the event on when the change is saved. The table comes
when something has to be sent on later, such as the lines of a talk that the page did not hear.
The package `futures-core` was approved by the owner on 28 December 2026 for this step.
**Answer: used as recommended, not confirmed by the owner.** It adds nothing, and the table can come at
any time.

**F48. Until when can "Send it back" on a task be undone?** Found on 28 December 2026 in step 2.1.
`R2-Task-SentBack` offers "Undo" while Erik already works on it again. An undo then would call work
done that is being changed.
Recommendation: until the agent starts again. After that the page does not offer it. The run loop
(step 2.2) leaves a moment for it, as long as the message with "Undo" is shown.
**Answer: used as recommended, not confirmed by the owner.** It can change without losing anything.

**F49. How often may an agent try before the owner sees it?** Found on 28 December 2026 in step 2.2.
The journey "One task" shows a task that failed and one that the owner sent back. It does not say how
often an agent and its checker may go back and forth, or how often one step may ask for something that
the owner refuses.
Recommendation: three times. Then the task is "Failed", with the last words of the checker, or with
"One step asked three times for something that was not done." The owner decides what comes next. Two
more reasons to fail have words of their own: "This try gave no proof that the work was done." and "The
agent gave an answer that cannot be used."
A new try needs new proof, also for work that was sent back in part. So the sentence speaks of this try.
A step does one thing, until the owner sends the work back or lets the agent try again. The checker alone
does not change that. If the step wants more, the task fails with "One step wanted to do more after
something had already been done." or, when the service gave no clear answer, "Nobody knows whether
something was done, and the agent wanted to do it again." So nothing happens twice without the owner.
An agent also hears the owner's answer only eleven minutes later, when it can no longer be undone, so that
it never goes on from an answer that changes.
**Answer: used as recommended, not confirmed by the owner.** The number is one line in the program.

**F50. Does an action that the owner already approved still run when its agent is paused?** Found on 28
December 2026 in the review of step 2.2. A paused agent begins no step. But something the owner said yes
to runs when its ten minutes are over, also when the agent was paused in between. The emergency stop is
different: it takes the yes back.
Recommendation: leave it. The owner said yes to that very thing. "Undo" takes it back, but only for ten
minutes. Something approved for a later day runs on that day, also when the agent is paused by then. Only
the emergency stop holds that up.
**Answer: as it is now, not confirmed by the owner.**

**F51. Where does the page of one task differ from its frames?** Built in step 2.6, filled in by F37.

1. **Left out until their steps:** "Ask Erik" (came with 2.10), "Do this differently next time" (2.13), the call
   (phase 8), and "See the 3 reports" and "See what customers wrote", which have
   no data.
2. **The menu is the wide one**, as on every page so far. The frame has the narrow one.
3. **A picture is not shown, only what it shows in words, with a link.** An agent gives the address, and
   loading it would tell a stranger's server when the owner looks. It is shown once Growth OS keeps
   pictures itself.
4. **A number names its source and time** (R-16, R-17), which the frame does not.
5. **"Leave it done"** in the dialog, where the frame says "Cancel" (R-38).
6. **"Checks the work"** in place of "Checks before shipping", because most work is not shipped.
7. **The dialog says** "Erik starts again in a few seconds. Until then you can undo it." The frame says "at
   once", and promises that what was shipped stays live, which the page cannot know.
8. **The time counts only while an agent is at it**, not in the queue, during a stop, or while the task
   waits for the owner.
9. **A task that waits for the owner is in no frame:** "Needs your answer.", "Erik needs your answer" and
   "Open the question".
10. **Other new words:** "Erik could not finish this", "Erik did not start again", "Maya sent this back",
    "Erik starts again in a moment.", "Erik is working on it again.", "Say what should change.", "Use at
    most 2,000 letters.", "It was not sent." or "It may not have arrived." with "Check your connection,
    then try again." or "Try again in a few minutes.", "It was not sent back", "It was not undone", "Your
    Undo may not have arrived", "Your Undo came too late", "Undone. The task stays done.", "Erik may be
    working again", "This task has moved on. Look at it again, then decide.", "Open in" with the name of
    the site, and "2 h 55 min".

**Answer: used**, by F37.

**F52. Where does the page of one agent differ from its frames?** Built in step 2.7, filled in by F37 and
with F30 as recommended.

1. **Left out until they work:** "Ask" (came with 2.10), "Call" (phase 8), "Models" (2.18), "What she learned"
   (2.13), "Performance", "Suggest a tool" and "Monthly review" (phase 3). So are the figures without a
   source: customers, cost per customer, and what the agent costs until the router counts calls (2.3).
   "Part of today's plan" has no data. The page goes back to the company chart until a business has its
   page.
2. **A question is opened, not answered in place.** The frame has "Raise to €600" and "Keep €450" with one
   line of why. The page of the question also has the cost and what happens with no answer (R-06), and the
   box for "Always do this" (R-05). So there is one pink button, "Open the question".
3. **Stuck means that the last task failed**, with its words and "Open the task". "Sign in again" comes with
   the services of phase 3.
4. **Before a pause it says** "Clara finishes the step in progress and starts nothing new. What you already
   approved still happens." (F50) The frame says that the ads keep running, and that Maya is told, which
   nothing does yet.
5. **A pause without an answer** says "Clara may still be working", with "Try again". It never looks like a
   pause that holds. A start that nobody answered says "Clara may be working again", and
   a level "It may not be saved".
6. **"Paused", "Stopped", "Stuck" and "Free"** stand beside the dot. The frame of a paused agent still says
   "Working".
7. **After an emergency stop**, in no frame: "You stopped all agents", "Clara goes on when you start the
   team again." and "Open Settings".
8. **"Keep it as it is" and "Keep Clara working"** in the dialogs (R-38). No text says "she" or "he".
9. **Other new words:** "Nothing to do right now", "No tasks yet.", "It was not saved", "Clara did not start
   again", "There is a newer pause. Look at it again, then decide.", "Saved. It counts from Clara's next step.", and the levels in a few words: "Can only propose.",
   "Does the work and tells you.", "Does the work and logs it."
10. **Every change is in the log:** a new permission, a pause and a start again, with who did it.

**Answer: used**, by F37.

**F53. What does R-10 mean while no agent can change another one?** Found in step 2.7. The rule says that a
manager cannot change, pause or read past an auditor. Only the owner has a way to change or pause an agent
today.
Recommendation: the database refuses an auditor (Guard, Checker, Security reviewer) that reports to anyone but
the owner, and one function says who stands above whom. The tools of step 2.4 ask it before an agent reads
about another one.
**Answer: used as recommended, not confirmed by the owner.**

**F54. Where does the company chart differ from its frames?** Built in step 2.17, filled in by F37 and with
F25 and F30 as recommended.

1. **Left out until they work:** "Hire an agent", "Copy an agent" and the open positions (F25), "Performance"
   (phase 3), "Models" (2.18), and what each team costs (2.3). So the line at the top says "Who reports to
   whom. 36 agents."
2. **Every agent of a business is in its card.** The frame shows up to three and says that the card opens the
   whole team, which has no page. Every agent has to open its own (step 2.17).
3. **The largest businesses come first.** The frame sorts by cost, which nobody counts yet. The line says it:
   "Showing 4 of 11, the largest first."
4. **What an agent is there for** ("Plans the day, leads the morning call") has no data yet.
5. **The owner "Decides, and approves money and publishing".** Hiring and calls come later.
6. **A card names one person only when all in it report to that one**, its manager aside, and says "you" when
   that is the owner. Otherwise it says how many they are, and each agent says "Reports to Maya". In the
   example data Expense notes reports to Victoria, as Ruth is no manager. The frame says Ruth.
7. **Auditors stand apart by their role**, whatever team they are in (R-10).
8. **New words:** "No agents yet", "They stand here as soon as there is one.", "0 agents" for a business
   without its own, and "One business so far." when shared teams are there already.
9. **"Back"** leads from an agent and from a task to the business, as in the frames. Without a single business it leads
   from an agent to the chart, and from a task to its agent.

**Answer: used**, by F37.

**F55. Where does the map as a list differ from its frame?** Built in step 2.14, filled in by F37 and with
F27, F28 and F30 as recommended.

1. **Left out until they work:** the city and the switch to it (Q13), money, customers and goals on a card
   (F28), the steps of the idea factory (phase 4), the next call (phase 8), and what a business does until
   somebody wrote it.
2. **The page has its name at the top**, as every other page. The frame begins with the search.
3. **Production opens "Not built yet"** (F5), with the way back. A business (F64) and an industry (F80) have their pages.
4. **What needs you most comes first** in each place: Act, then Watch, then by name. The frame has no rule.
5. **A business that nobody measured has no health mark.** The card of the design system would call it good.
6. **A business stands in Production until it launches**, and then in its industry. One without an industry
   stands under "Without an industry".
7. **"Happening now" says who is at a task at this moment**, and since when.
8. **After a stop, or while its agents are paused, nothing is called running** (R-09): "Stopped or paused in
   1 team", or "2 agents, 1 stopped or paused". Whoever finishes a step still works, as in Settings. A
   business that is paused as a whole is called paused (F81). The frame shows a day on which everybody works.
9. **Every industry has the same icon.** The frame gives each its own. The table has a place for one, which
   nothing fills yet.
10. **New words:** those of point 8, "Without an industry", "Victoria (Chief) and 4 others.", "Nobody works here yet.",
   "Businesses are validated, designed and built here.", "Decisions for you", "Nobody is at a task right
   now.", "No business or place matches", "Check the spelling, or look for another word." and "in 1 team".

**Answer: used**, by F37.

**F56. Where does the command menu differ from its frame?** Built in step 2.20, filled in by F37 and with F30
as recommended.

1. **Calling someone and asking are left out** (phase 8, and step 2.10, which added "Ask" as a page). So the field says "Go to a page, a
   business or an agent", and when nothing fits "Nothing is called that.", without "Press Enter to ask the
   Chief instead."
2. **Before anybody types** the inbox, the stop and the look come first, then every page, business, industry
   and agent. The frame shows six of them and no rule.
3. **What begins with the letters comes first**, then a word inside the name, then the rest.
4. **"Stop all agents" always asks the same question as Settings** (R-09), also when an older answer says that
   every agent stands still. While a stop is on its way, Settings opens and says how far it is. The line "Also reachable with Ctrl K, then "stop"." is back in Settings (F21).
5. **It does not open over another question** that waits for an answer.
6. **New words:** "Page", "Industry", "Loading businesses and agents" and "Not all businesses and agents are
   here. Check your connection."

**Answer: used**, by F37.

**F57. Where does Overview with real data differ from its frame?** Built in step 2.19, filled in by F37 and
with F28 as recommended.

1. **Left out until they have a source:** money in, out and left over, revenue for each agent, the way to $1M,
   AI spend (step 2.3 counts it first), best and worst, keep or drop, suggestions of the lab, and today's
   calendar.
2. **"Key numbers" has the agents that work and the businesses.** A business is live from the stage of selling
   on. "Show all" comes with its page.
3. **"For you to do" has the other decisions**, without the one that is asked beside it. Reminders with a date
   come with the calendar.
4. **"Happening now" is the same as on the map**, and says how many are stopped or paused.
5. **What is older than 15 minutes says from when it is** (R-17), also when no question to the server has
   failed, for example after the computer slept. Then the banner has "Showing what we knew at 10:15." alone,
   without "Connection lost". That holds on every page.
6. **New words:** "8 of them in live businesses" and "4 of them live".

**Answer: used**, by F37.

**F58. What does the memory of the agents do where the frames are silent?** Built in step 2.12, without its
screen (step 2.13).

1. **A role is a word**, so "Every manager" is everyone whose role is "Manager", however it is written.
2. **"This one is right" deletes the other fact**, which can come back for seven days like any other (R-08).
   Then both disagree again.
3. **Correcting one of two facts does not settle them.** The owner also says that both are right, as the frame
   offers.
4. **After seven days a deleted memory stays in the database**, and nobody can bring it back or see it. Whether
   it is erased for good is a question for step 2.13.
5. **No agent uses its memory yet.** The run loop hands it over with the first model (step 2.3).

**Answer: used**, by F37.

**F59. Where do the Memory page and lessons differ from their frames?** Built in step 2.13, filled in by F37
and with F30 as recommended.

1. **Left out until they work:** "Add" (phase 3), the lessons that agents use most (no agent uses its memory
   before step 2.3), and the team of Linnea and Henrik.
2. **The rules of "Always do this"** are described in F62.
3. **What was deleted stands at the end of the page for seven days**, with "Bring it back". R-08 gives the seven
   days, and no frame shows where.
4. **The search finds while you type**, also in the source and in the names. So there is no button "Search".
5. **"Both are right"** stands alone. The frame adds words that somebody would have to write.
6. **Each pair of facts that disagree is asked by itself**, also when three disagree, and each press settles
   only the two that are shown. When another window settled them already, nothing changes and the page says so.
7. **No button is called "Cancel"** (R-38 beats the frame): "Keep the old words" and "Close without saving".
8. **A lesson whose answer was lost says "It may not be saved. Look in Memory before you save it again."** Sent
   twice it would stand there twice.
9. **A lesson is meant for everyone in the business at first**, as in the frame, but for the agent alone when it
   belongs to a shared team. Everyone in the business would not be the one who did the work.
10. **The kind and the search are not in the address of the page**, as the notes have it. They end with the page.
11. **After seven days a deleted memory stays in the database**, where nobody sees it (F58). Whether it is erased
   for good then is your decision. Until you decide, nothing is erased.
12. **"What Clara learned"** instead of "What she learned", because nobody says how an agent is called. It has
   the last five lessons that are for this agent.
13. **Other new words:** "Only Clara", "Everyone", "Every manager", "Nothing of this kind yet.", "Nothing in memory
   matches", "Say what is true.", "Saved. Agents use the new words.", "Deleted. Agents no longer use it.",
   "Settled. The other one is deleted.", "Settled. Agents use both.", "Each of them can come back for 7 days.",
   "Until 1 January 2027, 10:15", "It was not saved.", "It may not be saved.", "It was not deleted", "It may not
   be deleted", "It was not settled", "It may not be settled", "It did not come back", "It may not be back",
   "This memory was deleted meanwhile", "Say what to do differently.", "Lesson saved for Erik.", "Lesson saved
   for every developer.", "Nothing is left.", "2 results are of another kind.", "Saved. Agents use neither until you say which is right.", "The other
   one is deleted. Another fact still disagrees.", "These two are settled. Another fact still disagrees.", "This
   has changed meanwhile. Look at it again, then decide." and "A memory can come back for 7 days."

**Answer: used**, by F37.

**F60. What does an agent do at its monthly limit, and what does the owner read?** Built in step 2.3. R-26 and
`R7-Hire-4` say "At the limit she stops and asks." No frame shows the question itself.

1. **The question** comes to the inbox under money: "Raise the monthly limit of Clara to €75?", "Raise it to €75,
   or leave it until 1 January.", "Clara has used €49.98 of €50 for AI this month. The next step could pass the
   limit.", "Up to €25 more a month." The buttons are "Raise the limit" and "Keep €50".
2. **The new amount** is half as much again, in steps of €5, or more when the next call alone needs more. It
   counts for later months too.
3. **After a yes** the owner reads "Limit of Clara raised to €75" and "Clara goes on with the work." The agent goes
   on within half a minute. "Undo" takes away what that yes added. What was spent stays spent. When something goes
   wrong and the limit is not raised after a yes, the agent asks again about eleven minutes later.
4. **After a no** the owner reads "Limit of Clara stays at €50" and "Clara stops until 1 January." Eleven minutes
   later, when the no can no longer be undone, the open work of the agent ends as "Failed", with "The monthly
   limit for AI is reached, and it was not raised." Otherwise it would say that it runs while nobody works on it.
   From then on the agent does nothing until the next month. "Try again" fails at once, and it does not ask twice.
5. **Without an answer** the question ends with the month: "the limit stays at €50, and Clara waits until 1 January."
   Then the agent goes on with what the new month allows.
6. **The month is that of Helsinki.** A call counts for the month in which it began. What a call can cost at most
   counts until it is over, also when the provider never said how it ended. While a call goes on that is in the way of
   the next one, the agent waits for it and the owner is not asked.
7. **Other reasons why work fails:** "No AI model answered for more than an hour.", "No AI model is set for this kind of
   work." and "This work holds personal data, and no AI model that may see it is set for it."
   They say nothing about the work itself. So "Try again" goes on where the work was, and when only the check was
   missing, only the check is done.
8. **The checker** pays its own calls from its own limit, and also stops there. Then the task waits for that question.
   Every open task of an agent at its limit says that it waits for the owner and leads to the question, also one
   that was sent back.
9. **What agents remember goes to their model.** Only the kind of work says whether it holds personal data. So a memory
   with personal data can reach a model outside the EU when the work itself is marked as free of it. The
   owner chooses the models (F66), and before a provider is connected it cannot happen. Before a provider
   outside the EU is added this needs an answer. Recommendation: a memory can be marked as personal, and is
   then only given to models that may see it. A task that began with personal data keeps
   that, also when its kind of work is marked otherwise later (step 2.4).
   **Answer: yes,** by the owner on 30 December 2026: memories with personal data are kept away from providers outside the EU. Until memories can be marked,
   such a model gets none of them (F83, point 5).
10. **A stop that lasts past the end of a month** brings back a question about the month before, beside a new one with
   the same title. A yes to both raises the limit once, and the other says that it was not done. This is rare and does
   no harm, so it is left.

**Answer: used as recommended, not confirmed by the owner.**

**F61. What do the first agents read, and what can they prove with it?** Built in step 2.4 with F26 as
recommended.

1. **An agent reads about its own business only.** One that belongs to no business reads about the business of its
   task. Work for no single business reads nothing. Questions belong to the business of the agent who asks. What a
   shared agent asks while it works for a business is not among them, and the words of the numbers say so.
2. **It reads** the questions to the owner, the answers, the tasks, and what the AI models cost, of the last 24 hours, 7
   days or 30 days.
3. **What auditors asked and found is left out** for everybody but an auditor (R-10), also for managers. That includes
   what was wrong with the work of others when an auditor checked it. What their
   models cost is in the sum, because a sum without it would be wrong.
4. **An agent can prove something only with a number that a tool counted.** It names the number, and Growth OS writes the
   proof, with the source "Growth OS" and the time. The checker says whether that number shows the work.
5. **Everything in these records counts as personal data**, because answers and tasks can name people. After reading,
   only a model that may see personal data goes on with the task (R-20). The same holds after a checker whose work is
   marked as personal, because what it says goes back to the agent.
6. **Eight looks in one step are the most.** After that the work fails. A step whose models need more than four minutes
   begins again, up to 15 times in one to two hours, and reads and pays again. The monthly limit counts all of it.
7. **New words** for numbers that prove something: "Questions from agents of this business in the last 7 days", "Open
   questions from agents of this business", "Answers to agents of this business in the last 7 days", "Tasks done in the
   last 7 days", "Tasks that failed in the last 7 days", "Tasks that are not finished" and "Cost of AI in the last 7
   days", also with "in the last 24 hours" and "in the last 30 days". A call that is still going on is not in the cost.
8. **New words** when work fails: "The agent wanted to use something that it is not allowed to use.", "The agent looked
   things up again and again and came to no result." and "The AI models were too slow to finish a step."
9. **Nobody has a tool yet.** The first list comes with the first business (step 2.9), from a file that the owner reads.

**Answer: used as recommended, not confirmed by the owner.**

**F62. How do the rules of "Always do this" look in Memory?** Built in step 2.13 as F33 was answered. No frame shows
a rule.

1. **A rule stands under "About you"**, with "Your answer to Clara (Ads manager), 25 December." and for whom it counts.
   Its menu has only "Delete". Other words would allow something else, and that needs a new yes.
2. **Deleting asks first:** "Take this rule back?", "It ends at once. It can come back for 7 days, but only as a note.",
   "Take the rule back" and "Keep the rule". Then "The rule has ended." It does not promise that you are asked from now
   on, because another rule, or what the agent may do alone, can still cover it.
   There is no "Undo", because it would not bring the rule back.
3. **What the rule let through and what has not started yet does not run.** The agent has to ask for it again, and
   then the question comes to you, unless another rule covers it. What was done stays done.
4. **The note that can come back** says "No longer a rule: " and the old words, so that no agent takes it for a yes. A rule
   that ends with "Undo" on its answer leaves no note.
5. **Only the gate knows which rules count.** Memory shows what the gate says, and agents are not told about their rules.
6. **"You can change this in Memory."** in `R1-Question` is "You can take this back in Memory.", because the amount cannot
   be changed there.
7. **"Money, publishing, messages to real people and live trades wait for you, except money moves you allowed in a
   rule."** is the new line in `R1-Inbox` (F33). The page of an agent says the same, and where its level is chosen it says
   "wait for you at every level, except money moves you allowed in a rule." Their old words, "always wait for you", were
   no longer true with such a rule.
8. **Only for repeats (R-05):** the gate refuses an offer without "Last time", so you always read what you decided before.
   It does not check that this is true. The first agent that makes such an offer has to take it from the records.
9. **When it is not certain:** "The rule still counts" and "The rule may still count".
10. **Open: may a new "Always do this" take the place of the old one for the same thing?** Today both count, and each
   stands in Memory with its own "Delete". So after €150 and later €50 a month, €150 still goes through until you take the
   first one back. Recommendation: yes, your last word counts, also when it allows less. It makes the gate stricter, and what
   the gate does is for you to decide.

**Answer: points 1 to 9 are used**, by F33 and F37. **Point 10 is open.**

**F63. How does an agent read public web pages?** Built in step 2.5 with F26 as recommended.

1. **The owner lists sites, not single pages.** With "example.com" on the list, every public page of it can be read.
   "www.example.com" is another site and is listed on its own.
2. **Only `https` addresses.** A site that has none cannot be read.
3. **An agent goes nowhere that a page points to.** It is told where the page is now, and can read that page when its
   site is on the list too. So it cannot tell whether a link to a site that is not listed is dead.
4. **The limits** are 20 seconds and 2 MB for a page, and 40 pages in one try of a step or of an answer to you. A whole
   task has no total of its own: a step that fails is tried up to 15 times and work can be sent back, so pages are limited there by the time and the
   monthly limit of the agent. An answer has three tries. Only pages in
   UTF-8 or in western European letters are read as text. Of any other, an agent learns only its status and its kind.
5. **Sites see "GrowthOS"** as the name of the reader. `robots.txt` is not looked at, because the owner lists the sites.
6. **The list is a column of the business** and no new table. It is filled with the first business (step 2.9).
7. **Turning a page into text** is done with `html5ever`, the reader inside `scraper`, on its own. `scraper`, which F31 allows, brings three
   packages under the MPL 2.0, which `deny.toml` does not allow. The owner chose `html5ever` on 30 December 2026.
8. **An agent makes up no address.** In each step it begins at the front page of a site, and then opens only addresses
   that a page it read points to. Otherwise a stranger's words on a page could make it write what it knows into an
   address, and the site would get it. So a page that nothing points to cannot be read. Of one page, the first 1,000
   links count. What is left: the choice between links tells a site a little. A page that has a link for each of a thousand
   words could get one word with each page, so about 40 in a try of a step, and as many again in the next one. Such a page has to stand on a site that the
   owner listed.
9. **New words that the owner reads** as proof: "Pages that were looked at", "Pages that are not there, of 12 looked at",
   and beside a page "which leads to another page", "which is not there" and "which could not be opened".
   While an agent looks for an answer to you: "Reading public pages".
10. **What an agent cannot see.** Nothing on a page is run, so a site that is drawn by a script looks empty to it. It is told
   so. Words that a page hides are given like the others. A link whose address is written so that nothing can be made of
   it is left out, so an agent does not find that mistake. Signs that nobody sees are taken out, and two numbers that only
   their place or a line through them keeps apart, such as "€19" and a small "99", get a space.
    A comma or a point at such a place stays, so "4," beside "200" reads "4,200". The words that describe a picture are left out.

**Answer: used as recommended, not confirmed by the owner. Point 7 is the owner's answer.**

**F64. Where does a business differ from its frames?** Built in step 2.16, filled in by F37 and with F5, F27, F28 and F32
as recommended.

1. **"Product", "Growth", "Operations" and "Finance" keep their place** and say "Not built yet" (F5). A business opens on
   "Now" (F81).
2. **The page shows the teams that a business has.** The frame has four, the example data one for each business. A shared
   team stands there too while it works for the business.
3. **The plan of a team is its work:** what is not over, and what ended today. The frame knows "doing now", "next" and
   "done". There is also "waits for you", "sent back", "failed" and "stopped or paused" (R-09).
4. **Every figure of a goal names its source and time** (R-17): "From Stripe, 09:50." A goal that nothing measured says
   "Target 8. Nothing has measured it yet." Nothing measures goals until their sources are connected (F28).
5. **What went well always leads to a task that is done, with proof** (R-15). When you send that task back, it is no win any
   more, also not when a later try is done. The last three of each are shown, so both have the same room. Agents write them from the first real task on (2.9).
6. **When the words of a goal change, its figure goes**, because something else is counted then. With another target only,
   it stays. The old goals are kept in the database.
7. **"Maya thinks 20 is reachable, 25 is not."** is left out until agents can be asked (2.10), and so is "Ask Rosa for a
   plan now". The page without a plan says "The work of an agent stands here as soon as it has a task."
8. **The goal can also be set when there is no plan yet.** That frame has no goal at the side.
9. **"Back" leads to the industry** (F80), and to the map before a launch or without an industry. An agent and a task go back to
   their business (F54).
10. **The week begins on Monday in Helsinki.** What you sent back counts also after the work was done again.
11. **While it loads**, the page has the name and the state that the map already knew. Opened by a link it says "Business"
   until the answer is there. "Good, selling" is made of the health and the step, so the reason in "Act, too few talks" and
   "day 20 of 28" are left out: nothing records them yet.
12. **A target is a whole number.** "2,5" is refused, "12,500" and "12 500" are read as thousands.
13. **When the goal was changed meanwhile**, by another window or later by an agent, the page says "Meanwhile the goal is
   ... with the target ... Save again to replace it." and saves only then.
   It knows of a change after half a minute at most. Until then the last one who saves wins, and the old goal is kept.
14. **New words:** those above, "Parts of this business", "8 agents stopped or paused", "No goal yet.", "Set a goal", "Set the team goal", "Keep the goal" and "Not now" in place of
   "Cancel" (R-38), "Say what the team should reach.", "Write a whole number above 0.", "Use at most 1,000,000,000.", "The
   goal is saved.", "The goal was not saved.", "The goal may not be saved." and "No work today."

**Answer: used**, by F37.

**F65. How does asking an agent work, and where does it differ from its frames?** Built in step 2.10, filled in by F37.
The picture is `docs/evidence/step-2.10-ask.jpg`.

1. **Who answers.** "Whoever knows best" is the Chief, who answers or passes the question to one agent that is not paused or stopped.
   It passes on once, and whoever gets it answers. Without a Chief you choose an agent.
2. **A number names its source, or you do not see the answer.** An agent that gives a number without a source is told so and
   has one more try. After that the page says that there is no answer, and why. A source is a memory that the agent was
   shown, or something that Growth OS counted for this answer. "Nobody knows" with a number in it is refused in the same
   way; only how to find out may have one, such as "ask ten customers". What an agent was shown word for word, a memory, your focus or its own question, proves only
   the numbers that stand in it, so an agent that works a number out itself is refused as well. A number is compared as it is written: €50 and €50.00 are the same, "four" and "4" are not, because "four" can be the beginning of "four hundred". Whether a number fits what was counted or read on a page is
   not checked: that is why the source stands there with its time. Numbers written as words, such as "four", are held to the same for the common ones.
3. **The steps stay** above the answer. The frame drops them, but its own words promise "the steps they took".
4. **"Clara knows this best, and looks it up now."** in place of "I am asking her."
5. **A question costs money** like any work of an agent. It counts against the monthly limit of whoever answers, and of a
   business when the agent works for one. The kind of work is called "answers", and each agent needs an AI model for it. Until
   one is connected (F24), every question ends with "No AI model is set for this work."
6. **After a stop or a pause nobody looks anything up**, and the page says so. That holds in the middle, too: no model is
   asked and nothing is read any more. All agents who look for one answer share 4 minutes to begin something, and after three
   tries that broke the page says that something went wrong.
7. **Asking more stays in the same talk.** The agent is told the question and the answer before it, and waits until that one is
   over. An answer goes on only to the agent who gave it, or to one of the same business. What an auditor found goes to
   auditors alone (R-10). The others are told only what you asked, and the Chief also who answered. "Ask" above the title leads to a
   new question. "Ask more" under an answer leads to the field (F68).
8. **Left out until their steps:** "Set the focus" (2.15), and "Or talk" with "Call Victoria" (phase 8). In the command menu "Ask" is a page, and Enter does not ask
   the Chief, because a slip would cost money.
9. **The suggestions "What needs me today?", "Which business lost money this week?" and "Show it per week" are left out**,
   because nobody could answer them yet: an agent reads only the records of its own business, and there is no money in them.
   **Open: may the Chief read the records of every business?** Recommendation: yes, only to read, so that "What needs me
   today?" can be answered. Until you say so, the Chief passes such questions on.
10. **New words:** "There is no answer", "Your question was not sent", "Your question may not be sent", "Nobody is there to
   ask.", "You can ask as soon as an agent works here.", "Maya (Manager) answers.", "Looking through the records of Growth
   OS", and the reasons why there is no answer:
   - "Nobody is there to ask."
   - "Clara is paused, so nobody works on this."
   - "The business of Clara is paused, so nobody works on this."
   - "The team of Clara is stopped, so nobody works on this."
   - "No AI model is set for this work."
   - "This work holds personal data, and no AI model that may see it is set for it."
   - "The monthly limit for AI is reached. The question is in your inbox."
   - "The monthly limit for AI is reached, and it was not raised."
   - "The agent is busy with other work. Ask again in a few minutes."
   - "The AI models gave no answer. Ask again in a few minutes."
   - "The agent wanted to use something that it is not allowed to use."
   - "The agent looked things up again and again and came to no result."
   - "The agent gave an answer that cannot be used."
   - "The agent gave a number and could not say where it is from, so it is not shown."
   - "Something went wrong on our side. Ask again in a few minutes."
11. **A question that is on its way** stands in the talk with "Looking it up", and the field waits until the server has it. If
   you open another page meanwhile, you stay there, and find the question under "Asked lately" when it arrived. When it did not, only
   the page "Ask" says so, and not after you left it. After "Your question may
   not be sent", look there first: "Try again" can ask, and cost, a second time.

**Answer: used as recommended, not confirmed by the owner. Point 9 is open.**

**F66. Where do the models differ from their frames?** Built in step 2.18, filled in by F37 and with F30 as recommended.

1. **Left out until they work (F30):** trying a model on past work, the suggested changes, decision models with their
   table, "Try before a switch", who picks the model of a new agent, and "Add a provider". A decision model that a
   provider offers is listed, and nobody can choose it.
2. **Another model counts from the next task.** A task goes on with the model that it began with. Another try of a task
   takes what is chosen by then, from its first question on, so a new model helps when the old one did not answer.
3. **The old model becomes the backup**, as in the frame. You can take another backup, and never none.
4. **"Undo" brings back both** for as long as its message is shown. The server allows it for ten minutes, like an answer
   (R-08). It is in the log who changed what.
5. **Whether work holds personal data is not asked here.** It comes with the agent (step 2.9). Models that may not see it
   stand apart under "May not do this work", with the reason, and the server refuses them (R-20).
6. **"About €7 for the work of this month."** is what the words of this month would have cost with that model. The frame
   says "About €7 a month", which nobody knows before the month is over. Without work there is no figure.
7. **What the models cost adds up to the stored calls.** A call that is still going on is left out. Less than one euro is
   "Under €1". Amounts in two currencies stand side by side.
8. **A provider "has not answered since 09:50"** when a call had no answer and none of its models that are in use answered
   since. When only one of its models is silent, that one says "Does not answer". It says how many agents work with their
   backups because of that, or "No agent works with its backup." "Costs and access" and what the backups cost more are left out.
9. **The monthly limit of a provider** is left out, because the limits are those of the agents (R-26).
10. **"Rules" are two sentences and no switches:** personal data stays in the EU, and there is always a backup.
11. **Kinds of work have their short name**, such as "Ad copy", because that is what is stored. The frame has "Write ad copy".
12. **New words:** those above, "Models hosted outside the EU never see personal data.", "Does not answer", "Nothing yet",
   "Only as a backup", "and as a backup", "No single business", "No agent has a model yet.", "Agents need a model to do any
   work. Connecting one here comes in a later phase.", "No AI model is set for Clara yet, so no work can start.", "This work
   holds personal data, so only models in the EU that are allowed to see it may do it.", "It runs outside the EU.", "It is
   not allowed to see personal data.", "It is paid in another currency than the limit of Clara.", "No other model may do
   this work, so there is no backup. Nothing can be changed.", "Keep it as it is", "Clara uses ... for ad copy from the next
   task.", "Clara has ... as the backup for ad copy from the next
   task.", "Another model was chosen meanwhile", "A model that is gone", "This work holds no personal data, so models outside
   the EU may do it too.", "This work holds no personal data.", "Answers to your questions", "Checking the work of others", "Nothing was changed.", "It may not be changed.", "The model was not changed back", "The model may not be changed
   back", "This model may not do this work. Choose another one." and "Choose the model again."

**Answer: used**, by F37.

**F67. How does asking before you answer work, and where does it differ from its frame?** Built in step 2.11, filled in by F37.
The frame is `R1-Question-AskBack`, and the picture is `docs/evidence/step-2.11-ask-back.jpg`.

1. **You ask whoever asked you**, and nobody else. It is told its own question with the proof, and answers by the same rules as
   on the page "Ask" (F65). Asking answers nothing, moves no deadline, and changes nothing that you decide about.
2. **"Ask Clara" beside yes and no** leads to the field. Both are there while the question is open. After your answer, or when the
   time is over, the talk can still be read, without a field.
3. **"Where this comes from"** stands under the talk, as on the page "Ask", because each number names its source (R-16). The frame has
   none. A number that already stands in the question may name "The question of Clara" or a proof of it as its source. No other
   number may, because Clara is not shown again what the proof says. It needs a memory or something she looks up. The question is
   shown beside it only when a number of the question is in the answer too.
4. **What an agent wrote into a question counts as personal data.** Nobody can tell whether it holds a name, so only AI models
   that may see personal data answer here (R-20).
5. **Left out:** the first line of Clara, who says nothing before she is asked, and the suggestions "What if it stops working?" and
   "Show the cost per week", because no agent writes suggestions yet. "Set the focus" waits for 2.15, as in F65.
6. **When Clara has reached her monthly limit for AI** and asks you to raise it, she cannot answer about that question either. The page
   says that the limit is reached.
7. **A question that failed stays in the talk** when you ask something else. Asked again right after that, in the same words, it
   takes the place of the one that failed. If you answer Clara while she still looks something up, she finishes that, and it can be read afterwards.
8. **New words:** "The question of Clara". All others are those of F65.

**Answer: used as recommended, not confirmed by the owner.**

**F68. How does an answer become a task, and where does that differ from its frames?** Built in step 2.11, filled in by F37.
The frames are `R3-Ask-Answer`, `R3-Ask-Unknown` and `R3-Ask-Task`, and the picture is `docs/evidence/step-2.11-task.jpg`.

1. **Whoever answered writes the task, for itself.** It names the kind of work, one that it has an AI model for, and one to eight steps.
   Writing it costs money like an answer (F65, point 5). A task with a number that nobody had said is thrown away (R-16).
2. **A task that moves money, publishes, writes to real people or trades is a question first** (R-01). It starts only after your yes, once,
   and when you can no longer undo that yes, which takes 10 minutes. Without an answer it does not start, and the question is over
   after a week.
3. **The agent itself says which of these its task does**, and is told to name one when it is not sure. It can be wrong. That
   opens no second way: each step that acts asks you when it comes, whatever the agent said about the task. A yes to start a task is a yes to nothing else.
   But its list alone decides which task asks you before it starts, so a task can begin that should have asked.
4. **Any other task starts at once**, because you asked for it. It has no "Undo", because an agent works on it then. The page says "It has started." and leads to it.
5. **"Undo" leaves the task**, which is a "no" to its question, and leads back to the answer. From there it can be turned into a task again.
6. **"Turn this into a task" also stands under "This is a guess-free answer".** The frame has "Let Sofia ask ten customers", but no
   agent writes the words of a button. The task goes to whoever answered, who may not be Sofia. "Leave it" leads to a new question.
7. **One answer becomes one task.** A second press goes on with the first. Only when nothing came of it another one is written.
   When you leave a task, have another one written, and then take back your "no", both can stand in the inbox. Only the
   first that starts does. Of the other the inbox says "You said yes, and it did not work".
8. **Added states:** while it is written, after your yes, stopped by the emergency stop before it started, started, left, when there is
   no task, and when it is not known whether there is one. Pressing what did not arrive again never makes a second task.
   After your yes "Open the question" leads to where you can still undo it. The line of a task has the same tick in every state, also when the task
   does not start, because the part of the design system that it is made of always has one.
9. **What the page "Ask" does not tell:** when you ask more after a task, the talk names the task and no longer how it stands. Whoever you ask knows the answer and the title of the task. "Asked
   lately" holds your questions and no tasks. A task that waits stands in the inbox, and one that runs with its agent.
10. **New words on the page:** "Writing the task", "There is no task", "There may be no task yet", "Everything was stopped before it
   started. You are asked again when the team starts.", "You said yes, so it starts soon.", "It has started.", "It does not
   start.", and after "It needs your yes because it": "trades with real money", "writes to real people", "publishes something". Those of the
   question in the inbox: "Start this task for Clara: ...?", "Start it, because you turned an answer into this task.", "Nothing to start it. The
   AI it uses counts toward the monthly limit of Clara, and anything else that a step costs is asked about when it comes.", "Start
   the task", "Leave it", "Task for Clara approved", "Clara begins when this can no longer be undone, and each step that matters
   still goes through you.", "Task for Clara left", "The task does not start." The reasons why there is no task:
   - "Whoever gave this answer is not there any more."
   - "The agent has no kind of work that this task could be."
   - "Nobody checks the work of this agent, so it cannot get a task."
   - "This answer is a task already."
   - "The agent wrote a number into the task that nobody had said, so the task was thrown away."

   The other reasons are those of F65.

**Answer: used as recommended, not confirmed by the owner.**

Found on 29 December 2026, when the phase 3 plan was drafted (`plans/pending/phase-3-access.md`). All eight wait for the
owner. Step 3.1 needs none of them.

**F69. May the vault use `ring` and `zeroize`?** Needed before step 3.3.
`ring` encrypts the secrets. `zeroize` wipes a key from memory after use. Both are in Growth OS already, because the
encrypted connections to mail and the database use them. They would now also be named by us, so nothing new comes in.
Recommendation: yes, with the intake checklist in `docs/quality/security.md`. No encryption is written by us.
**Answer: as recommended,** by the owner on 30 December 2026.

**F70. Where does the master key live?** Needed before step 3.3. It opens every other key.
Recommendation: in a file outside the database that only the program may read, named by a server setting. It is made once by a
command on the server, never shown, and never sent in a message. The owner keeps a copy apart from the copies of the database.
Without it every connection has to be made again, but nothing else is lost.
**Answer: as recommended,** by the owner on 30 December 2026.

**F71. May part A add its table?** Needed before steps 3.2 and 3.3.
The data model has `secrets`, and more columns on `providers`: its secret, its limit and whether it is connected.
Recommendation: yes, both belong to `connect`. What a provider cost is counted from the calls and not stored, unlike in the data model.
The tables for services are asked about with part B.
**Answer: as recommended,** by the owner on 30 December 2026.

**F72. Which model providers can be connected, and who says where they run?** Needed before step 3.4.
The frame lists five, lets the owner choose "In the EU" or "Outside the EU", and has "Another provider, by its address". A wrong choice
would let personal data out of the EU (R-20), and a wrong address would give a key away. It is also open what happens to
memories with personal data before a provider outside the EU works here (F60, point 9).
Recommendation: only the provider of F24, and only in the EU. The place and the address are fixed in the program and shown. Every other provider is a
small step of its own when the owner wants it, and one outside the EU first needs the answer to F60. No provider by its address.
**Answer: as recommended,** by the owner on 30 December 2026. Later that day the owner said about F24: "I can choose
Mistral or any other." How we read it, not confirmed by the owner: "only the provider of F24" no longer holds, and each provider in the frame
that runs language models gets its small step, Mistral first, then OpenAI, Claude models, Gemini models and DeepSeek. We chose the
order. We keep the rest: the place and the address are fixed in the program, no provider by its address, and one outside the EU
waits for the answer to F60, point 9. That came on the same day, and with it: "Just build everything."

**F73. Do we ask OpenAI to let Growth OS use a ChatGPT plan?** Needed before those frames are built.
Recommendation: not now. Only the owner can ask OpenAI, and a key does the same.
**Answer: as recommended,** by the owner on 30 December 2026.

**F74. Is what the owner changes in "Costs and access" the yes itself?** Needed before step 3.2.
The gate asks about every change of a key or a limit that an agent wants. The frames let the owner set a limit and add, replace and
remove a key in a dialog, without a question in the inbox.
Recommendation: as in the frames. The log keeps who changed what and when, and never the key. An agent has no way to it.
**Answer: as recommended,** by the owner on 30 December 2026.

**F75. How does Growth OS warn before the limit of a provider?** Needed before step 3.2.
R-26 warns at 80% and stops at 100%. The frames of a provider show only 100%, where "agents move to their backups and you are asked".
Recommendation: from 80% on a message stands on "Costs and access" that says how much is left. At 100% the agent whose step
did not fit asks to raise the limit, once a month for a provider, like for its own limit. Without another provider the work waits.
**Answer: as recommended,** by the owner on 30 December 2026.

**F76. Is there one limit for the AI of the whole company before Budgets?** The frames show "€2,310 of €3,000" for all agents. Budgets come in
phase 6.
Recommendation: no. Until then each agent has its limit, each provider gets one, and the page shows the sum of the agents' limits.
**Answer: as recommended,** by the owner on 30 December 2026.

**F77. Where does "Costs and access" differ from its frame?** Built in step 3.1, filled in by F37.

1. **Left out until they work:** the connections, "Suggest a service", the limit and the state of a provider with "Manage" and "Connect"
   (steps 3.2 to 3.5 and part B), "Change", which leads to Budgets (phase 6), and "See the last check". No provider stands there that
   Growth OS does not know.
2. **The limit under "AI spend this month"** is the sum of the limits of all agents. Each agent stops at its own (R-26). Agents of a
   business that you dropped no longer count, and what they cost this month stays in the sum.
3. **"Headquarters and auditors"** are those of the company chart. An auditor in the team of a business counts here. A group that
   cost nothing this month is left out.
4. **"Cost per finished task"** is what all calls of the tasks cost that were finished in that month, shared by their number and rounded up. It
   counts the checker and earlier tries, also when they were in the month before. A task that failed or was sent back is not
   finished. The answers to your questions are in the spend and not in here.
5. **"Last used"** is when a model of the provider last answered.
6. **Less than one euro is "Under €1"**, and what is left is rounded down, so it never says more than there is. Two currencies stand by themselves.
   The minus sign stands only before a full amount.
7. **Added states:** loading, no provider, no finished task, nothing left, no agent with a limit, when the bar and what is
   left are not there, a group of which no agent has a limit, when nobody is counted, and the page that could not be loaded.
8. **New words:** "Where the models of the agents come from, and what the AI costs.", "Hosted in the EU and outside it. What runs outside
   never sees personal data.", "Not used yet.", "The limit is that of all agents together. Each one has its own.", "Nothing left
   this month", "Each agent only reaches the tools named for it.", "No task yet", "No task", "Agents need a model to do any work. Connecting one
   here comes later.", "Costs and access could not be loaded" and "The agents keep working inside their limits. Only this page is
   missing.", "this month" after the cost of a provider instead of "of a €2,200 limit", and "All agents spent … of …", which is only
   read out.
9. **A provider that decides** says "1 model in use" like any other, and not "1 decision model in use, Jev 1.13". The providers stand in the
   order of their names.

The picture is `docs/evidence/step-3.1-access.jpg`.

**Answer: used**, by F37.

**F78. How does the limit of a provider work, and where does it differ from its frames?** Built in step 3.2, filled in by F37.

1. **No provider has a limit until you set one.** Its row then says "€1,740 of a €2,200 limit" and else "€1,740 this month". The
   limit is a whole amount above 0, in the currency of the provider's models. A model that is paid in another currency than the limit is not
   asked, because nobody could say when the limit is reached.
2. **At the limit** the agent whose step did not fit asks you once for that limit and month. "Raise the limit" on the page leads to that question
   in the inbox, so that there is one place to answer. When you kept the limit, or no agent has asked yet, the same button opens the dialog, and
   nothing on the page is pink.
3. **Work without a backup from another provider** waits for your answer. It looks again after ten minutes at the latest, and at once when you
   change the limit. When you keep the limit, it fails and says why, as at an agent's own limit. It waits also when the only other model does
   not answer.
4. **What you set in the dialog** is the yes itself (F74) and is written into the log. A step that is being checked in that moment still counts
   with the limit before. A question about the old limit stays in the inbox. A yes to it
   then changes nothing, because it names the limit that it was asked about. Undoing an earlier yes does not change it either. When you stopped
   the team whose agent asked, the question waits until you start that team again, and until then only the dialog changes the limit.
5. **Left out:** what the backups cost compared with it ("about twice as much"), because no price is compared yet, "Connected", the key,
   "Replace the key" and "Remove" (steps 3.4 and 3.5).
6. **Other words than the frame:** "Save the limit" and "Keep the limit" instead of "Save" and "Cancel" (R-38), and "Not now" when there is
   no limit yet.
7. **Added states:** near the limit, from 80% on (F75), the limit that you kept, work that stops, a provider without a limit, a limit
   that changed while you were writing, a wrong amount, saved, and not saved.
8. **New words:** "… is near its limit", "At the limit, agents move to their backups and you are asked." in that notice, "Change the limit",
   "… agents work with their backups.", "… agents have work without a backup from another provider, and that work stops.", "In the EU and outside it.
   What runs outside never sees personal data.", "No agent yet", "Write a whole amount above 0.", "Use at most …", "Meanwhile the
   limit is …. Save again to replace it.", "… may now cost … a month.", "The limit was not saved." and "The limit may not be saved."
   In the inbox: "Raise the monthly limit of … to …?", "Raise it to …, or leave it until ….", "… has cost … of … this month. The next step of … could pass
   the limit.", "Up to … more a month.", "Keep …", "Limit of … raised to …", "The agents go on with the models of ….", "Limit of … stays at …",
   "The agents work with their backups until …. Work without a backup from another provider stops." and "the limit stays at …, and the agents work
   with their backups until …. Work without a backup from another provider waits."

The picture is `docs/evidence/step-3.2-provider-limit.jpg`.

**Answer: used**, by F37.

**F79. How is the master key kept, and what do you do with it?** Built in step 3.3, after F70. Nothing is needed from you before there is a
host.

1. **It is made once on the server** with `growthos new-master-key FILE`. The command never shows it and never replaces a file. The program does
   not make one by itself, because a new key beside old secrets would look like a loss.
2. **You keep a copy** of that file, apart from the database and its backups. Whoever has both can read every key.
3. **The program does not start** without the file, with another key, or when others on the server may read the file. It names the setting
   `GROWTHOS_MASTER_KEY_FILE` and never what is in the file.
4. **Changing it** is a command as well, `growthos change-master-key`. Nothing that is connected has to be connected
   again, and when it is interrupted, the same command finishes it. The api and the worker are started again after it.
   Keep the copy of the old key as long as you keep backups of the database from before.
5. **On a machine for development** `just dev` makes one in the home folder, for the database of that machine.

No screen shows any of this, and no word on a page is new.

**Answer: used**, because it follows F70.

**F80. Where does the page of an industry differ from its frames?** Built in step 2.14 from `R2-Industry-Plain` and
`R2-Industry-One-Plain`, filled in by F37 and with F28 as recommended.

1. **Left out until they work:** money, customers and "Together" (F28), as the notes of the frames say, and "One business so
   far" with "See them", because no agent collects ideas yet (phase 4).
2. **It shows the businesses that were launched**, in the order of the map. Before that a business stands in Production.
3. **The icon is the same for each industry**, as on the map (F55).
4. **Whoever began a task last stands on the card**, with the name of the task: "Clara Test a new headline". The frame has
   words of its own for it.
5. **An industry without a business is no page.** A link to it opens Overview (F21).
6. **New words:** "1 business", "2 businesses, 1 fully running", "2 businesses, none fully running" and "3 businesses, all fully
   running". What is stopped or paused is not counted as running (R-09).

The picture is `docs/evidence/step-2.14-industry.jpg`.

**Answer: used**, by F37.

**F81. Where does a business, "Now", differ from its frames?** Built in the first part of step 2.15 from `R2-Biz-Now-Plain`,
`R2-Biz-PauseConfirm-Plain` and `R2-Biz-Paused-Plain`, filled in by F37 and with F28, F30 and F50.

1. **A business opens on "Now"**, as the design says. Until this step it opened on "Plan and results" (F27, F64).
2. **Left out until they work**, as the notes of the frames say: money and customers (F28), the team index with "Performance"
   (phase 3) and calling the team (phase 8). Also "Talking about", because agents do not talk to each other yet, "For you
   to do" with the launch checks (phase 4), and the suggestions beside the field, because nobody could answer them yet (F65).
   "Set the focus" is in F82.
3. **The line on top says what the business does**, when somebody wrote it. The frame has a report of the week, which no agent
   writes yet.
4. **"Last decision" is your last answer about this business that still holds.** A yes that was not done, or that you took
   back, does not stand there.
5. **Pausing stops everybody**, also whoever answers customers. The frame says that customers still get answers from Sofia.
   That is not true yet: no agent is an exception. So the page says what really happens: everybody finishes the step in progress and starts
   nothing new, shared teams start nothing for this business either, and what you already approved still happens (F50).
6. **"Start again" starts nobody whom you paused alone.** A start that comes late ends no newer pause.
7. **The big number is how many agents there are**, and the line under it says what they do: "3 at a task, 1 waits for you, 1 free."
   The frame says "5 agents working" also when the business is paused, and nothing that stands still is called working (R-09).
8. **A paused business is called paused** on the map, in its industry and in its header, and each of its agents says "Invoice check is
   paused" with the way there. While it is paused its question waits in the inbox and not here, as on the page of a
   paused agent. An answer or an "Undo" that failed is said all the same. A task that
   nobody goes on with says "Stopped or paused. Started 09:20." on its page and "Stopped or paused, started 09:20" on the page of its
   agent, also after one agent was paused or everything was stopped. Before, both said "Running since".
9. **"Ask" goes to whoever leads the business**, and opens the talk. A question that was not sent stays, and can be sent again.
10. **New words:** those of points 5, 7 and 8, "Paused. Nobody starts anything new.", "Paused. 1 agent still finishes a step.", "Still
   happens", "What you already approved", "New steps and new tasks, also of shared teams", "Agents start nothing new. What you already
   approved still happens.", "Invoice check may still be working", "Invoice check did not start again", "Invoice check may be
   working again", "Open Invoice check" and "Nobody works here yet."

The picture is `docs/evidence/step-2.15-now.jpg`.

**Answer: used**, by F37. **Open: should support go on while a business is paused?** The frame wants that. Recommendation: yes, once
an agent answers customers (phase 5), as a choice in the dialog.

**F82. What does "Set the focus" do?** Built in the second part of step 2.15 from `R2-Biz-Focus-Plain` and `R2-Biz-FocusSet-Plain`,
filled in by F37 and with F32.

1. **Each agent reads the focus with its next step** for the business, also whoever checks work, answers you or writes a task,
   and a shared team while it works for this business. It says what comes first. It allows nothing: what needs your yes still needs it.
   A number in it can stand in an answer, with "The focus that you set" as its source (R-16). A business without agents of its own has
   no field for a focus, as it has none for a question.
2. **The page does not say "Maya changed today's plan"**, because no agent writes plans yet. It says "Each agent reads it with its
   next step." Once a manager writes the plan, that agent reads the focus too, and the sentence of the frame can come back.
3. **"Undo" works for ten minutes**, like an answer (R-08), and brings the focus before it back. After that you set another one.
4. **The focus that counts stands beside the last decision**, under "Focus". The frame shows it only right after it was set.
5. **What waits for you still stands there** after a focus was set. The frame has the focus in its place.
6. **At most 500 letters**, because it goes with every step of every agent of the business and costs money each time.
7. Both are in the log. The words stay as you wrote them.
8. **New words:** "The focus that you set", "New focus: ... Each agent reads it with its next step.", "The focus was not set", "The focus may not be set", "The
   focus still counts", "The focus may still count", "Another focus counts now. Look at it again, then decide." and "This can no longer be
   undone. Set another focus instead."

The picture is `docs/evidence/step-2.15-focus.jpg`.

**Answer: used**, by F37.

**F83. How does the owner connect a provider of models, and where does it differ from its frames?** Built in step 3.4 from
`R7-Access-Provider`, `R7-Access-Provider-Error` and `R7-Access-Provider-Added`, after F24, F72 and F74.

1. **"Connect and test" tries the key first.** It asks the provider which models the key may use, which costs nothing. Only a key that was
   taken goes into the vault. Then its models can be chosen, its limit is set, and the log says who connected it and when.
2. **Why a key was not taken** is said at the field, in our words: the provider refused it, the account cannot pay, the key may not
   use the models, or the provider did not answer. The last one says nothing about the key, so it is not told as a refusal. The
   notes of the design want the provider's reason. Its words can repeat the key, so they are never shown (R-19).
3. **"Where it runs" is told and not chosen,** and there is no provider by its address (F72).
4. **For Mistral it says** "In the EU, Norway, Iceland, Liechtenstein and Switzerland.", which counts as in the EU since the owner's answer to F24. The dialog asks
   the owner to turn off training with API data at Mistral first, because Growth OS cannot see or change that, and so does the one that replaces the key.
   A Mistral that was connected before that answer shows the right place, and its models see personal data only after its key was replaced.
   A model that the program does not know never sees any.
5. **A model that may see no personal data gets no memories,** because nothing says yet which of them hold any (F60, point 9). It cannot
   name one as a source either. When its backup may see personal data, the backup gets them. What was said with a memory can repeat it, so from
   then on the task or the talk counts as personal and goes only to models that may see that.
6. **The list has only providers that Growth OS can connect to.** Today that is Mistral. The others follow in step 3.4b.
7. **The limit is empty at first.** The €300 in the frame is an example, and an amount of money is the owner's to choose.
8. **Another provider chosen in the dialog empties the key,** so that a key never goes to a provider that it is not from. The key is also gone when the
   dialog closes.
9. **A provider that is known without a key** says so in its row and has "Connect". Another key for one that is connected comes in step 3.5.
10. **Left out:** "Elias (R&D lead) tries them on past work before he suggests any", because no agent does that yet. In its place stands "Choose them in
    Models." "Models" without a provider leads here with "Add a provider".
11. **The row of a new provider** does not say "Connected today", because the page does not know the day, and says "0 models in use" and "Not used yet" in place of
    "No agent uses it yet". When two windows connect the same one, the second reads that its key and limit were not kept.
12. **New words:** "Not connected, so none of its models is asked.", "Paste the key first.", "Mistral was not connected.", "Mistral may not be connected.",
    "Hosted in the EU and EFTA.", both sentences in point 4, "No agent uses its models yet. Choose them in Models.", "Its models that agents use are asked from now on.", "Mistral was
    connected in another window meanwhile. This key and this limit were not kept.", "Agents need a model to
    do any work. Connect a provider, then choose which model does which work.", "The key is right, but the account cannot pay. Look at the credit and the limits of
    your account at the provider, then try again.", "The key is right, but may not use the models. Allow it at the provider, or paste another
    key.", "The provider did not answer, so the key was not tried. Try again in a few minutes.", "This provider is connected already. Look at it again."

The picture is `docs/evidence/step-3.4-provider.jpg`. It was built from Mistral's documentation, and nobody has tried it with a real key.

**Answer: used**, by F37.

**F84. How does the owner replace the key of a provider, and what of step 3.5 comes later?** Built in the first part of step 3.5 from
`R7-Access-Provider-Manage`, after F74.

1. **"Manage" says when the key was saved,** and "Replace the key" leads to a dialog with one field.
2. **The new key is tried first,** as in F83. Only one that was taken takes the place of the old one, which is deleted in the same step. After a refusal
   the old one stays and goes on working. The log says who replaced it and when.
3. **The old key is only deleted here.** At the provider it stays valid until the owner ends it there, and the dialog says so. After a leak that matters
   more than the new key.
4. **The frame leads to the dialog for a new provider.** That one also asks for the provider and the limit, which stay as they are, so this one leaves them out.
5. **"Remove" comes with the second provider** (step 3.4b). The last connected one cannot be removed, so today there is none to remove. For the same reason
   "Manage" does not offer it yet.
6. **Only the server says that a new key counts.** Without its answer the page says "The key may not be replaced", also when the day beside the key is a new one,
   because another window can have replaced it. Trying the same key again does no harm.
7. **New words:** "Replace the key of Mistral", "The old key works until the new one was tried, and is deleted then. At Mistral it stays valid until you end it
   there.", "Test and replace", "Keep the old key", "Mistral works with the new key.", "The key was not replaced.", "The key may not be replaced."

The picture is `docs/evidence/step-3.5-key.jpg`.

**Answer: used**, by F37.

**F85. What does the owner see when the program cannot start in a browser?** Found on 30 December, when the page stayed empty on the owner's Mac.
The cause was ours: `Commands.tsx` and `commands.ts` are one name on a Mac, so the wrong file was loaded and nothing started. One of them has another name now, and a test holds that
no two files share one. The owner confirmed on the same day that the page opens.
No frame shows it. After 8 seconds without anything on the page it says "Growth OS did not start" and "Load the page again. If it stays like this,
update your browser, or open the page in another one."

**Answer: used**, by F37.

**F86. How does OpenAI come in, and what does it cost in euros?** Built in step 3.4b from `R7-Access-Provider-OpenAI-Key` and
`R7-Access-Provider-OpenAI-Key-Added`, after F60, F72 and F73.

1. **It is connected like Mistral,** by key (F83). "With my ChatGPT plan" is left out (F73), so the choice between the two is left out as well.
2. **Its models see no personal data and no memories,** because its usual address promises no place (R-20). OpenAI also has an address for the EU. Using that one needs a
   step of its own, when the owner wants it.
3. **A dollar counts as €0.95.** OpenAI bills in dollars, and the limits of the agents are in euros, as in the frame. The rate of 30 December 2026 was €0.9437, rounded up. The dialog
   says it. A rate that is looked up every day would need another service.
4. **Two models:** GPT-6.2 Sol for everyday work and GPT-6 Luna for simple, frequent work. The largest one costs four times as much as Sol and is left out until the owner wants it.
5. **When a provider is connected, work that waited for its limit goes on,** as it does after a new limit.
6. **When a model does not want to do something, the backup is asked,** whichever provider it is from, and does the rest of this try. The one that refused is not asked again in it, because
   that would cost the same again. When the backup is silent or at a limit, the work waits for it as always. When it refuses too, the task ends with "The agent gave an answer that
   cannot be used."
7. **New words:** "OpenAI bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ. OpenAI keeps what agents send for up to 30 days, or longer when it suspects misuse."

The picture is `docs/evidence/step-3.4b-openai.jpg`.

**Answer: used**, by F37. The owner was told points 2 to 4 on 30 December 2026.

**F87. How do Claude models come in?** Built in step 3.4b from `R7-Access-Provider-Claude` and `R7-Access-Provider-Claude-Added`, like OpenAI (F86).

1. **Lists say "Anthropic, Claude models",** and sentences say "Anthropic", as in the frames.
2. **Its models see no personal data and no memories,** because Anthropic offers no place in the EU (R-20).
3. **Three models:** Claude Opus 5.6 for the hardest work, Claude Sonnet 5.6 for everyday work and Claude Haiku 5.5 for simple, frequent work. The owner chooses in Models.
4. **The sentence under the key** in the frame says that a Claude plan cannot be used, so a key is the only way. The dialog has no choice between the two, so it says only where the key is from.
5. **New words:** "The key is from the Claude Console. Anthropic bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ. Anthropic keeps what agents send for up to 30 days, or longer when it suspects misuse."
6. **A key for the whole organization is refused** with "The key is for the whole organization. Make a key for one workspace at the provider, then paste that one." Anthropic wants such a key only
   together with the name of a workspace, and the dialog has no field for it.

The picture is `docs/evidence/step-3.4b-claude.jpg`.

**Answer: used**, by F37.

**F88. How does DeepSeek come in?** Built in step 3.4b like OpenAI (F86). The frames only have its name in the list.

1. **Its models see no personal data and no memories,** because it runs in China (R-20).
2. **The dialog warns before the key goes in,** that DeepSeek stores data in China and may train its models with it. That is from its privacy policy, and it also concerns what is no personal data, such as
   the plans of a business. The owner was told on 30 December 2026. DeepSeek has a switch against training in the account, and the dialog asks the owner to turn it off first. Whether it also holds for what
   comes through the API is not said anywhere, so "may train" stays.
3. **Two models:** DeepSeek V4 Pro for everyday work and DeepSeek Flash for simple, frequent work.
4. **We count its price at peak hours,** which is twice the other one, so the real bill is lower.
5. **New words:** "DeepSeek stores data in China and may train its models with it, so first turn off "Improve the model for everyone" in your account there. It bills in dollars. Growth OS counts a dollar as €0.95, so the bill can differ."

The picture is `docs/evidence/step-3.4b-deepseek.jpg`.

**Answer: used**, by F37.

**F89. How do Gemini models come in?** Built in step 3.4b from `R7-Access-Provider` and `R7-Access-Provider-Added`, like OpenAI (F86).

1. **Its models see no personal data and no memories.** The frames say "In the EU" and "Hosted in the EU". Google's terms promise no place, so we tell it as outside (R-20). The owner was told on 30 December 2026.
2. **Lists say "Google, Gemini models",** and sentences say "Google", as in the frames.
3. **Three models:** Gemini Carbon for the hardest work, Gemini Helium for everyday work and Gemini 3.5 Flash-Lite for simple, frequent work.
4. **New words:** "Google may store what agents send in any country where it has facilities, keeps it for 55 days to find misuse, and does not train its models with it. Its prices are in dollars. Growth OS counts a dollar as €0.95, so the bill can differ."

The picture is `docs/evidence/step-3.4b-gemini.jpg`.

**Answer: used**, by F37.
