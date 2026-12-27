# 7 Agents, access and memory

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Agents · Company chart

**Flow**

```
/settings → /agents → an agent → /agent/:id
(Hire an agent → hiring form) (open position → Hire) (copy an agent to another business → dialog → hiring form, filled in) (one business only)
```

**Handoff notes**

- Route: /agents (lives inside Settings, by your choice in the brief)
- Data: GET /agents/chart → {owner, units[]:{title, reportsTo, cost, agents[]:{name, role, face}, open?}}
- Auditors report to the owner. That is drawn as its own card beside Headquarters, not under any manager.
- States: Default, One business only, Copy (Dialog).
- A11y: the chart is a set of labelled lists, so it reads in order without lines. Every agent is a button.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Chart` | Owner · Agents · Company chart · Default | step | [R7-Chart.jpg](../screenshots/part1/R7-Chart.jpg) |
| `R7-Chart-One` | Owner · Agents · Company chart · One business only | state | [R7-Chart-One.jpg](../screenshots/part1/R7-Chart-One.jpg) |
| `R7-Chart-Loading` | Owner · Agents · Company chart · Loading | state | [R7-Chart-Loading.jpg](../screenshots/part1/R7-Chart-Loading.jpg) |
| `R7-Chart-All` | Owner · Agents · Company chart · All 11 businesses | step | [R7-Chart-All.jpg](../screenshots/part1/R7-Chart-All.jpg) |
| `R7-Chart-Copy` | Owner · Agents · Company chart · Copy an agent | step | [R7-Chart-Copy.jpg](../screenshots/part1/R7-Chart-Copy.jpg) |

## Owner · Agents · Performance

**Flow**

```
/agents → Performance → /agents/performance → an agent → /agents/:id/performance → What would help → Switch the model → switched → Undo
(By business) (a suggestion → Models, the request for a new service, or the R&D lab) (no index yet → company chart) (could not load → Try again)
```

**Handoff notes**

- Routes: /agents/performance?order=low|high|business&business=, /agents/:id/performance
- Data: GET /performance → {company:{index, delta}, bands:{good, watch, act, tooNew}, agents[]:{agent, business, index, band, delta, holdsBack, help?:{kind:model|source|service|method|job, text, target}}}. GET /agents/:id/performance → {index, parts[4]:{name, points, of, proof}, history[], peers[], help[]:{kind, title, proof, expectedIndex?, cost, state}}.
- The index: work accepted the first time 40, done on time 25, goal reached 20, cost against agents with the same job 15. Under 20 finished tasks there is no index. Each part names the proof behind it.
- Bands use Health, so the state is a shape and a word: Good from 75, Watch from 60, Act under 60.
- A suggestion is shown only with its proof: a model was tried on the agent's own past work, a service passed the two checks. Each suggestion links to the place where it is decided, so there is one place for each decision: Models, the service request, the R&D lab, the job.
- Switch the model here is the same action as on the agent's page (PATCH /agents/:id/models). It is pink (Button turn) because it waits for the owner.
- States: Default (lowest first), By business, One agent, Model switched (Banner with Undo), Loading, No index yet, Could not load.
- System Additions: Help card (20), Data table (3).
- A11y: the index is a number followed by the band in words. The table has row and column headers.

**UX suggestion**

One number per agent is easy to read and easy to trust too much. So the index never stands alone: each row says what holds the agent back, and the agent's page shows the four parts with the proof for each. Agents with fewer than 20 tasks get no number.
Lowest first is the default order, not highest. The page is for deciding where to help, not for ranking.
Cost counts for 15 of 100 only, and only against agents with the same job. Otherwise the index would reward cheap models that do worse work.

**Not drawn**

Templates, not drawn one by one: Performance · One agent is one page for all 46 agents, drawn for Tomas. Performance · One business chosen is one table for all 11 businesses, drawn for Table notes. On the business page each agent in the team list carries the same index number and Health mark, from the same data.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Performance` | Owner · Agents · Performance · Lowest first | step | [R7-Performance.jpg](../screenshots/part1/R7-Performance.jpg) |
| `R7-Performance-Loading` | Owner · Agents · Performance · Loading | state | [R7-Performance-Loading.jpg](../screenshots/part1/R7-Performance-Loading.jpg) |
| `R7-Performance-Empty` | Owner · Agents · Performance · No index yet | state | [R7-Performance-Empty.jpg](../screenshots/part1/R7-Performance-Empty.jpg) |
| `R7-Performance-Error` | Owner · Agents · Performance · Could not load | state | [R7-Performance-Error.jpg](../screenshots/part1/R7-Performance-Error.jpg) |
| `R7-Performance-Highest` | Owner · Agents · Performance · Highest first | step | [R7-Performance-Highest.jpg](../screenshots/part1/R7-Performance-Highest.jpg) |
| `R7-Performance-OneBusiness` | Owner · Agents · Performance · One business chosen | state | [R7-Performance-OneBusiness.jpg](../screenshots/part1/R7-Performance-OneBusiness.jpg) |
| `R7-Performance-Business` | Owner · Agents · Performance · By business | step | [R7-Performance-Business.jpg](../screenshots/part1/R7-Performance-Business.jpg) |
| `R7-Performance-Agent` | Owner · Agents · Performance · One agent | step | [R7-Performance-Agent.jpg](../screenshots/part1/R7-Performance-Agent.jpg) |
| `R7-Performance-Agent-New` | Owner · Agents · Performance · An agent too new for an index | step | [R7-Performance-Agent-New.jpg](../screenshots/part1/R7-Performance-Agent-New.jpg) |
| `R7-Performance-Agent-Switched` | Owner · Agents · Performance · One agent, model switched | state | [R7-Performance-Agent-Switched.jpg](../screenshots/part1/R7-Performance-Agent-Switched.jpg) |

## Owner · Agents · Hire an agent, test, trial and review

**Flow**

```
/agents/hire: 1 Describe → 2 Role and job → 3 Models and checks → 4 Limits → 5 Check → Start the test → results → Hire for a trial → trial → monthly review → Keep
(Back on every step) (step 3 → Change → pick a model for that task → Use this model → your choice is marked, with what Victoria suggested) (step 3 → a task that is a decision → Change → a decision model for it → Use the decision model) (no decision model in the region of this data → Add a provider, or keep one language model) (a model may not see this data → Use the suggestion) (test failed → Change and test again) (Stop)
```

**Handoff notes**

- Route: /agents/hire?step=1..5, then /agents/:id/test|trial|review
- Data: POST /agents/draft {sentence} → the Chief returns a filled draft: {business, role, job, name, reportsTo, models[]:{task, model, backup, decision?:{research, decide, sureEnough, whenLessSure, fallback}}, checker, tools[], limit, permission, schedule, judgedOn}
- Models: GET /models?task= → [{id, name, provider, hostedInEU, allowed, why?, lastTest:{good, of, speed, cost}}]. Models that may not see the task's data are listed apart with the reason, and cannot be picked without seeing it.
- Validation: per step, on Next. A model that may not see a kind of data is refused with the reason and a suggestion (Banner tone act, at the table).
- Test: POST /agents/:id/test runs past cases, sends nothing to anyone. Returns results and a model comparison.
- Back keeps what was typed. Leaving the form saves a draft.
- States: five steps, Pick a model (Dialog, one for each task), Your own choice, Model not allowed, Test results, Test failed, Trial, Monthly review.
- System Additions: Stepper (five numbered steps), Model picker (16).
- Model names, prices and hosting are examples. The live list comes from the providers connected in Costs and access.
- A11y: the stepper is an ordered list, the current step is named in the page header.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Hire-1` | Owner · Agents · Hire an agent · Step 1, describe | step | [R7-Hire-1.jpg](../screenshots/part1/R7-Hire-1.jpg) |
| `R7-Hire-2` | Owner · Agents · Hire an agent · Step 2, role and job | step | [R7-Hire-2.jpg](../screenshots/part1/R7-Hire-2.jpg) |
| `R7-Hire-3` | Owner · Agents · Hire an agent · Step 3, models and checks | step | [R7-Hire-3.jpg](../screenshots/part1/R7-Hire-3.jpg) |
| `R7-Hire-3-Model` | Owner · Agents · Hire an agent · A model not allowed to see this data | state | [R7-Hire-3-Model.jpg](../screenshots/part1/R7-Hire-3-Model.jpg) |
| `R7-Hire-3-Pick` | Owner · Agents · Hire an agent · Pick a model, answering | step | [R7-Hire-3-Pick.jpg](../screenshots/part1/R7-Hire-3-Pick.jpg) |
| `R7-Hire-3-Pick-2` | Owner · Agents · Hire an agent · Pick a model, sorting | state | [R7-Hire-3-Pick-2.jpg](../screenshots/part1/R7-Hire-3-Pick-2.jpg) |
| `R7-Hire-3-Pick-3` | Owner · Agents · Hire an agent · Pick a model, reading | state | [R7-Hire-3-Pick-3.jpg](../screenshots/part1/R7-Hire-3-Pick-3.jpg) |
| `R7-Hire-3-Pair` | Owner · Agents · Hire an agent · A decision model for a decision | state | [R7-Hire-3-Pair.jpg](../screenshots/part1/R7-Hire-3-Pair.jpg) |
| `R7-Hire-3-Pair-Refused` | Owner · Agents · Hire an agent · No decision model in the region of this data | state | [R7-Hire-3-Pair-Refused.jpg](../screenshots/part1/R7-Hire-3-Pair-Refused.jpg) |
| `R7-Hire-3-Picked` | Owner · Agents · Hire an agent · Your own choice of model | step | [R7-Hire-3-Picked.jpg](../screenshots/part1/R7-Hire-3-Picked.jpg) |
| `R7-Hire-4` | Owner · Agents · Hire an agent · Step 4, limits | step | [R7-Hire-4.jpg](../screenshots/part1/R7-Hire-4.jpg) |
| `R7-Hire-5` | Owner · Agents · Hire an agent · Step 5, check and test | step | [R7-Hire-5.jpg](../screenshots/part1/R7-Hire-5.jpg) |
| `R7-Test` | Owner · Agents · Test · Results | step | [R7-Test.jpg](../screenshots/part1/R7-Test.jpg) |
| `R7-Test-Failed` | Owner · Agents · Test · Failed | state | [R7-Test-Failed.jpg](../screenshots/part1/R7-Test-Failed.jpg) |
| `R7-Trial` | Owner · Agents · Trial · Day 4 of 14 | step | [R7-Trial.jpg](../screenshots/part1/R7-Trial.jpg) |
| `R7-Review` | Owner · Agents · Monthly review | step | [R7-Review.jpg](../screenshots/part1/R7-Review.jpg) |

## Owner · Agents · Models

**Flow**

```
/agents → Models → /agents/models → tick the suggested changes → Use the ticked changes → confirm → changed today → Undo all three
(an agent in the table → /agent/:id → Models → pick a model for one task) (Add a provider → /access) (no provider connected → Add a provider) (a provider does not answer → agents work on their backups) (could not load → Try again)
```

**Handoff notes**

- Route: /agents/models?business=
- Data: GET /models/usage → {total, byModel[]:{model, provider, hostedInEU, usedFor, agents, costThisMonth, onBackup?}, byAgent[]:{agent, task, model, backup, costThisMonth}}. GET /models/suggestions → [{id, agent, task, from, to, test:{good, of, against}, monthlyDelta, by}].
- Submit: POST /models/suggestions/apply {ids[]} after the confirm Dialog. Each agent switches at its next task and the old model becomes the backup. Undo: POST /models/changes/undo {ids[]}.
- A suggestion is only shown after it was tried on past work. A model hosted outside the EU is never suggested for a task with personal data, and the server refuses it too.
- The button is pink (Button turn): changing a model costs or saves money, so it waits for the owner. No brand button on this page.
- Decisions: any task of any agent can be marked as a decision: {researches: a language model, decides: a decision model, sureEnough: 0..100, whenLessSure: again|ask|manager, fallback}. The researching model (the owner's System 2) returns prospects[]:{what, reason, wouldDisprove}. The decision model (System 1) is a different class of model, such as Jev from TypeSafe: it generates no text. It gets the prospects and the rules as its state and one typed question (yes or no, a choice, or a score), and returns the answer with a probability. At or above sureEnough the agent goes on. Below it, whenLessSure applies. The answer never replaces the owner's yes for money, publishing, messages to real people or live trades. Prospects, answer and probability are logged on the result. PATCH /agents/:id/models {task, decision}. It starts on paper or beside the old way, like any model change. GET /models/decisions → [{agent, task, researches, decides?, test:{better, worse, of, sureShare}, state:suggested|inUse|languageModelOnly, why?}]. The lab tests each decision task and says so when it brings no gain. The decision model runs in the region of the business's data: in the EU for European data, in the US for US-focused businesses (business.dataRegion: eu|us, set once per business). If it is not connected in the needed region, the Dialog says so instead of offering it. In hiring step 3 and on the agent page, a decision task opens this same Dialog.
- Rules: the two Switches work at once (PATCH /models/rules). "Personal data stays in the EU" is not a switch.
- States: Default, A decision model for one task (Dialog), In use, Confirm (Dialog), Changed today (the section itself, with Undo all three), A provider does not answer, Loading (Skeleton), No provider connected (EmptyState), Could not load (Banner tone offline).
- System Additions: Suggested change (17), Data table (3).
- Model names, prices and hosting are examples. The live list comes from the providers connected in Costs and access.
- A11y: each suggestion is one checkbox whose label names the agent, the task and both models. Tables have row and column headers.

**UX suggestion**

Your question asked for two things: choosing a model yourself, and getting a recommendation. They are kept apart on purpose. You choose on the agent's own page, one task at a time, with a test on past work before the switch. Recommendations come here, already tested, and you accept them with one tap.
Not done: one model for a whole agent. Drawn instead: one model for each kind of task, because sorting 200 messages and writing to a customer need different models. If you would rather pick one model per agent, the picker stays the same and the table loses its Task column.

**Not drawn**

Templates, not drawn one by one: Models · By agent is one table for every business, drawn for Invoice check and Table notes. A suggestion can be ticked or unticked in any mix, drawn for all three and for two of three.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Models` | Owner · Agents · Models · Default | step | [R7-Models.jpg](../screenshots/part1/R7-Models.jpg) |
| `R7-Models-Loading` | Owner · Agents · Models · Loading | state | [R7-Models-Loading.jpg](../screenshots/part1/R7-Models-Loading.jpg) |
| `R7-Models-Empty` | Owner · Agents · Models · No provider connected | state | [R7-Models-Empty.jpg](../screenshots/part1/R7-Models-Empty.jpg) |
| `R7-Models-Error` | Owner · Agents · Models · Could not load | state | [R7-Models-Error.jpg](../screenshots/part1/R7-Models-Error.jpg) |
| `R7-Models-All` | Owner · Agents · Models · Use the suggestions, confirm | step | [R7-Models-All.jpg](../screenshots/part1/R7-Models-All.jpg) |
| `R7-Models-Applied` | Owner · Agents · Models · Changed today | step | [R7-Models-Applied.jpg](../screenshots/part1/R7-Models-Applied.jpg) |
| `R7-Models-Unticked` | Owner · Agents · Models · One suggestion unticked | step | [R7-Models-Unticked.jpg](../screenshots/part1/R7-Models-Unticked.jpg) |
| `R7-Models-Two` | Owner · Agents · Models · Use two of three, confirm | state | [R7-Models-Two.jpg](../screenshots/part1/R7-Models-Two.jpg) |
| `R7-Models-Applied-Two` | Owner · Agents · Models · Two changed today | state | [R7-Models-Applied-Two.jpg](../screenshots/part1/R7-Models-Applied-Two.jpg) |
| `R7-Models-NoSuggestions` | Owner · Agents · Models · No suggestions this week | step | [R7-Models-NoSuggestions.jpg](../screenshots/part1/R7-Models-NoSuggestions.jpg) |
| `R7-Models-Business` | Owner · Agents · Models · Another business chosen | state | [R7-Models-Business.jpg](../screenshots/part1/R7-Models-Business.jpg) |
| `R7-Models-Backup` | Owner · Agents · Models · A provider does not answer | step | [R7-Models-Backup.jpg](../screenshots/part1/R7-Models-Backup.jpg) |
| `R7-Models-Pair` | Owner · Agents · Models · A decision model for one task | step | [R7-Models-Pair.jpg](../screenshots/part1/R7-Models-Pair.jpg) |
| `R7-Models-Pairs-All` | Owner · Agents · Models · Use the decision model for three, confirm | state | [R7-Models-Pairs-All.jpg](../screenshots/part1/R7-Models-Pairs-All.jpg) |
| `R7-Models-Pair-Set` | Owner · Agents · Models · A decision model in use | state | [R7-Models-Pair-Set.jpg](../screenshots/part1/R7-Models-Pair-Set.jpg) |

## Owner · Agents · Costs and access

**Flow**

```
/settings → /access → Connect or Sign in again → the service's own page → connected
(Manage → one service → Remove → confirm) (sign-in expired) (limit reached → Raise the limit) (Suggest a service → see New services)
(Model providers → Connect → paste the key, choose where it runs and the limit → Connect and test → connected → Open Models) (the key is refused → paste it again) (Manage a provider → change the limit, or replace the key)
(OpenAI → With my ChatGPT plan → Continue with ChatGPT → OpenAI's own page → connected) (Anthropic, Claude models → by key only → connected)
```

**Handoff notes**

- Route: /access
- Data: GET /connections → [{name, used, limit?, lastUsedAt, state:connected|expired|off}]. Secrets never leave the server: no key, token or password is ever in a response.
- Actions: OAuth on the provider's page. DELETE /connections/:id (danger, confirm).
- Model providers: GET /providers → [{name, hostedInEU, modelsInUse, spent, limit, lastUsedAt, state}]. POST /providers {provider, key, hostedInEU, limit} tests the key before saving. The key is write-only: it goes up once, is stored encrypted, and is never in any response, log or screen. PATCH /providers/:id {limit} or {key}.
- Plans: OpenAI lets an approved app use the owner's ChatGPT Plus or Pro plan through Sign in with ChatGPT. Growth OS has to be approved by OpenAI for plan usage first, the button must read Continue with ChatGPT, and the plan may only serve this app. Anthropic does not permit other products to offer sign-in with a Claude plan or to route requests through plan credentials, so Claude models connect by a key from the Claude Console or through a cloud provider. Checked on 25 December 2026. Check both again before building.
- Validation: a refused key shows the provider's reason at the field (Field error), and the field keeps focus.
- States: Default, Sign-in expired, Limit reached, Connect (Dialog), Remove (Dialog), Add a model provider (Dialog: by key, with a ChatGPT plan, Claude models by key), The key is refused (Field error), Provider connected (Banner, one for each), Manage a provider (Dialog, one for each).
- System Additions: Key field (18).
- A11y: the state is a word with an icon. The expired row's button is pink because only the owner can do it.

**UX suggestion**

A model provider is the first place where the owner types a secret into Growth OS. Every other connection signs in on the service's own page. Drawn: a key field that hides what is typed and never shows it again. Alternative: connect models through one gateway that offers sign-in on its own page, so no key is ever typed here. It costs a dependency on that gateway.
You asked about Claude and ChatGPT subscriptions. A ChatGPT plan can be connected by sign-in, once OpenAI approves Growth OS for plan usage. A Claude plan cannot: Anthropic only allows a key for products like this one. Both are drawn.

**Not drawn**

Templates, not drawn one by one: Manage and Remove are the same Dialogs for every model provider, drawn for Mistral and DeepSeek. Remove is offered on every provider that is not the last one connected.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Access` | Owner · Agents · Costs and access · Default | step | [R7-Access.jpg](../screenshots/part1/R7-Access.jpg) |
| `R7-Access-Expired` | Owner · Agents · Costs and access · Sign-in expired | state | [R7-Access-Expired.jpg](../screenshots/part1/R7-Access-Expired.jpg) |
| `R7-Access-Limit` | Owner · Agents · Costs and access · Limit reached | state | [R7-Access-Limit.jpg](../screenshots/part1/R7-Access-Limit.jpg) |
| `R7-Access-Connect` | Owner · Agents · Costs and access · Connect | step | [R7-Access-Connect.jpg](../screenshots/part1/R7-Access-Connect.jpg) |
| `R7-Access-Remove` | Owner · Agents · Costs and access · Remove, confirm | state | [R7-Access-Remove.jpg](../screenshots/part1/R7-Access-Remove.jpg) |
| `R7-Access-Provider` | Owner · Agents · Costs and access · Add a model provider | step | [R7-Access-Provider.jpg](../screenshots/part1/R7-Access-Provider.jpg) |
| `R7-Access-Provider-Error` | Owner · Agents · Costs and access · The key is refused | state | [R7-Access-Provider-Error.jpg](../screenshots/part1/R7-Access-Provider-Error.jpg) |
| `R7-Access-Provider-Added` | Owner · Agents · Costs and access · Provider connected | state | [R7-Access-Provider-Added.jpg](../screenshots/part1/R7-Access-Provider-Added.jpg) |
| `R7-Access-Provider-Plan` | Owner · Agents · Costs and access · Add a provider with a ChatGPT plan | step | [R7-Access-Provider-Plan.jpg](../screenshots/part1/R7-Access-Provider-Plan.jpg) |
| `R7-Access-Provider-Plan-Added` | Owner · Agents · Costs and access · Connected with a ChatGPT plan | state | [R7-Access-Provider-Plan-Added.jpg](../screenshots/part1/R7-Access-Provider-Plan-Added.jpg) |
| `R7-Access-Provider-OpenAI-Key` | Owner · Agents · Costs and access · Add OpenAI by key | state | [R7-Access-Provider-OpenAI-Key.jpg](../screenshots/part1/R7-Access-Provider-OpenAI-Key.jpg) |
| `R7-Access-Provider-OpenAI-Key-Added` | Owner · Agents · Costs and access · OpenAI connected by key | state | [R7-Access-Provider-OpenAI-Key-Added.jpg](../screenshots/part1/R7-Access-Provider-OpenAI-Key-Added.jpg) |
| `R7-Access-Plan-Limit` | Owner · Agents · Costs and access · The ChatGPT plan is at its limit | state | [R7-Access-Plan-Limit.jpg](../screenshots/part1/R7-Access-Plan-Limit.jpg) |
| `R7-Access-Provider-Claude` | Owner · Agents · Costs and access · Add Claude models, by key | step | [R7-Access-Provider-Claude.jpg](../screenshots/part1/R7-Access-Provider-Claude.jpg) |
| `R7-Access-Provider-Claude-Added` | Owner · Agents · Costs and access · Claude models connected | state | [R7-Access-Provider-Claude-Added.jpg](../screenshots/part1/R7-Access-Provider-Claude-Added.jpg) |
| `R7-Access-Provider-Manage` | Owner · Agents · Costs and access · Manage a provider | step | [R7-Access-Provider-Manage.jpg](../screenshots/part1/R7-Access-Provider-Manage.jpg) |
| `R7-Access-Provider-Manage-3` | Owner · Agents · Costs and access · Manage the decision model provider | state | [R7-Access-Provider-Manage-3.jpg](../screenshots/part1/R7-Access-Provider-Manage-3.jpg) |
| `R7-Access-Provider-Limit` | Owner · Agents · Costs and access · A provider at its limit | state | [R7-Access-Provider-Limit.jpg](../screenshots/part1/R7-Access-Provider-Limit.jpg) |
| `R7-Access-Provider-Remove` | Owner · Agents · Costs and access · Remove a model provider, confirm | step | [R7-Access-Provider-Remove.jpg](../screenshots/part1/R7-Access-Provider-Remove.jpg) |
| `R7-Access-Provider-Removed` | Owner · Agents · Costs and access · Model provider removed | state | [R7-Access-Provider-Removed.jpg](../screenshots/part1/R7-Access-Provider-Removed.jpg) |
| `R7-Access-Provider-Manage-2` | Owner · Agents · Costs and access · Manage a provider outside the EU | state | [R7-Access-Provider-Manage-2.jpg](../screenshots/part1/R7-Access-Provider-Manage-2.jpg) |

## Owner · Agents · New services

**Flow**

```
An agent needs a tool it does not have → Nora checks what is connected → Vera reads the terms → the request waits for you in Costs and access and in the Inbox → Connect it → sign in on the service's own page → on trial for 14 days → the trial ends → Keep it, or Remove it
(No → say why → kept in Memory, agents do not ask again) (Find another way → Nora answers tomorrow)
You suggest a service → Ask Nora to check it → her answer, here one against it → Connect it anyway, or No
(Manage → one service → what it may do, who uses it, this month → Change who may use it) (not used for 34 days → Remove it)
```

**Handoff notes**

- Routes: /access (grouped once there are more than eight connections), /access/requests/:id, /access/:id
- Data: GET /services/requests → [{id, service, askedBy:agent|owner, for:{agent, business}, why, cost, may[], mayNot[], data, hostedInEU, alreadyConnected?:{name, why}, checks[]:{by, verdict}, advice:fits|against}]. GET /services → groups[]:{name, rows[]:{name, used, state, trial?:{day, of}, idleDays?, cost}}. GET /services/:id → {may[], mayNot[], limit, dataSeen, users[]:{agent, right}, month:{…}, activity[], history}.
- Rule from the brief: an agent never signs up or pays. POST /services/requests/:id/answer {yes|no|other, reason?}. A yes only opens the service's own sign-in page. The connection exists when that page returns.
- Every new service starts as a trial of 14 days for the agents named in the request. At the end the owner decides again (Button turn). No answer in 7 days removes it.
- A no with a reason is saved to Memory as a lesson, and the platform scout does not suggest the same kind of tool to that business again.
- The owner's own suggestion goes through the same two checks. The scout may advise against it. The owner can still connect it.
- Who may use it: PATCH /services/:id/users. An agent reaches only the services named for it, checked weekly by the security reviewer.
- States: Request (Default, Sign in (Dialog), Connected, No with a reason, Another way), Your own suggestion (advised against, Sign in, Connected, No), Suggest a service (Dialog), Being checked, Many services, One service, Who may use it (Dialog), Trial ended, Kept, Not used.
- System Additions: Service request (19). Fact card (2).
- Service names and costs are examples.
- A11y: the request is one Question with its buttons first in the reading order. Facts are a list of term and value.

**UX suggestion**

The brief gives new tools to the R&D lab only. Drawn here: any agent can ask from inside a task, because that is where the need shows up, and the request always passes the same two checks before it reaches you. Trade-off: more requests. The "Already connected" line and the remembered refusals are there to keep that number low.
A new service never becomes permanent on the first yes. It runs for 14 days for the named agents, then you decide again.

**Not drawn**

Templates, not drawn one by one: One service is one page for all 16 connections, drawn for Google Ads, Google search data and Call notes. A service request is one page for every service, drawn for Calendly, the company register, a first charge and your own suggestion.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Access-Many` | Owner · Agents · Costs and access · Many services | step | [R7-Access-Many.jpg](../screenshots/part1/R7-Access-Many.jpg) |
| `R7-Access-Search` | Owner · Agents · Costs and access · Search results | state | [R7-Access-Search.jpg](../screenshots/part1/R7-Access-Search.jpg) |
| `R7-Access-Search-None` | Owner · Agents · Costs and access · Nothing found | state | [R7-Access-Search-None.jpg](../screenshots/part1/R7-Access-Search-None.jpg) |
| `R7-Access-Filter` | Owner · Agents · Costs and access · On trial | step | [R7-Access-Filter.jpg](../screenshots/part1/R7-Access-Filter.jpg) |
| `R7-Access-Filter-InUse` | Owner · Agents · Costs and access · In use | state | [R7-Access-Filter-InUse.jpg](../screenshots/part1/R7-Access-Filter-InUse.jpg) |
| `R7-Access-Filter-Idle` | Owner · Agents · Costs and access · Not used | state | [R7-Access-Filter-Idle.jpg](../screenshots/part1/R7-Access-Filter-Idle.jpg) |
| `R7-Access-Filter-Off` | Owner · Agents · Costs and access · Not connected | state | [R7-Access-Filter-Off.jpg](../screenshots/part1/R7-Access-Filter-Off.jpg) |
| `R7-Access-Suggest` | Owner · Agents · New services · Suggest a service | step | [R7-Access-Suggest.jpg](../screenshots/part1/R7-Access-Suggest.jpg) |
| `R7-Access-Suggested` | Owner · Agents · New services · Your suggestion is being checked | state | [R7-Access-Suggested.jpg](../screenshots/part1/R7-Access-Suggested.jpg) |
| `R7-Request` | Owner · Agents · New services · An agent asks for a service | step | [R7-Request.jpg](../screenshots/part1/R7-Request.jpg) |
| `R7-Request-OtherWay` | Owner · Agents · New services · Find another way | state | [R7-Request-OtherWay.jpg](../screenshots/part1/R7-Request-OtherWay.jpg) |
| `R7-Request-Connect` | Owner · Agents · New services · Sign in on its own page | step | [R7-Request-Connect.jpg](../screenshots/part1/R7-Request-Connect.jpg) |
| `R7-Request-Connected` | Owner · Agents · New services · Connected, on trial | step | [R7-Request-Connected.jpg](../screenshots/part1/R7-Request-Connected.jpg) |
| `R7-Request-Declined` | Owner · Agents · New services · No, with a reason | state | [R7-Request-Declined.jpg](../screenshots/part1/R7-Request-Declined.jpg) |
| `R7-Request-Cancelled` | Owner · Agents · New services · The sign-in was not finished | state | [R7-Request-Cancelled.jpg](../screenshots/part1/R7-Request-Cancelled.jpg) |
| `R7-Request-Key` | Owner · Agents · New services · A service that works with a key | step | [R7-Request-Key.jpg](../screenshots/part1/R7-Request-Key.jpg) |
| `R7-Request-Key-OtherWay` | Owner · Agents · New services · With a key, find another way | state | [R7-Request-Key-OtherWay.jpg](../screenshots/part1/R7-Request-Key-OtherWay.jpg) |
| `R7-Request-Key-Declined` | Owner · Agents · New services · With a key, no | state | [R7-Request-Key-Declined.jpg](../screenshots/part1/R7-Request-Key-Declined.jpg) |
| `R7-Request-Key-Connect` | Owner · Agents · New services · With a key, paste the key | step | [R7-Request-Key-Connect.jpg](../screenshots/part1/R7-Request-Key-Connect.jpg) |
| `R7-Request-Key-Connected` | Owner · Agents · New services · With a key, connected | state | [R7-Request-Key-Connected.jpg](../screenshots/part1/R7-Request-Key-Connected.jpg) |
| `R7-Request-Pay` | Owner · Agents · New services · A first charge | step | [R7-Request-Pay.jpg](../screenshots/part1/R7-Request-Pay.jpg) |
| `R7-Request-Pay-Approved` | Owner · Agents · New services · A first charge, approved | state | [R7-Request-Pay-Approved.jpg](../screenshots/part1/R7-Request-Pay-Approved.jpg) |
| `R7-Request-Pay-Declined` | Owner · Agents · New services · A first charge, no | state | [R7-Request-Pay-Declined.jpg](../screenshots/part1/R7-Request-Pay-Declined.jpg) |
| `R7-Request-Yours` | Owner · Agents · New services · Your suggestion, advised against | step | [R7-Request-Yours.jpg](../screenshots/part1/R7-Request-Yours.jpg) |
| `R7-Request-Yours-Declined` | Owner · Agents · New services · Your suggestion, not connected | state | [R7-Request-Yours-Declined.jpg](../screenshots/part1/R7-Request-Yours-Declined.jpg) |
| `R7-Request-Yours-Connect` | Owner · Agents · New services · Your suggestion, sign in | step | [R7-Request-Yours-Connect.jpg](../screenshots/part1/R7-Request-Yours-Connect.jpg) |
| `R7-Request-Yours-Connected` | Owner · Agents · New services · Your suggestion, connected | state | [R7-Request-Yours-Connected.jpg](../screenshots/part1/R7-Request-Yours-Connected.jpg) |
| `R7-Service` | Owner · Agents · One service · Default | step | [R7-Service.jpg](../screenshots/part1/R7-Service.jpg) |
| `R7-Service-Who` | Owner · Agents · One service · Who may use it | state | [R7-Service-Who.jpg](../screenshots/part1/R7-Service-Who.jpg) |
| `R7-Service-TrialEnd` | Owner · Agents · One service · The trial has ended | step | [R7-Service-TrialEnd.jpg](../screenshots/part1/R7-Service-TrialEnd.jpg) |
| `R7-Service-Kept` | Owner · Agents · One service · Kept after the trial | state | [R7-Service-Kept.jpg](../screenshots/part1/R7-Service-Kept.jpg) |
| `R7-Service-Unused` | Owner · Agents · One service · Not used | state | [R7-Service-Unused.jpg](../screenshots/part1/R7-Service-Unused.jpg) |

## Owner · Agents · Memory and lessons

**Flow**

```
/memory → search → a memory → Correct → saved
(Delete → confirm) (Add → note, link, file or voice note) (two facts disagree → pick one, or correct both) (empty → Add the first note)
```

**Handoff notes**

- Route: /memory?kind=&q=
- Data: GET /memory → [{id, text, kind:you|fact|event|method|lesson, source:{label, url?, date, by}, usedBy}]. Conflicts: GET /memory/conflicts → pairs. Agents use neither side until the owner picks.
- Actions: PATCH /memory/:id {text} keeps history. DELETE /memory/:id (danger, undo for 7 days). POST /memory {kind, text|url|file|audio}.
- Rule: answers given outside the private side are kept as rules here. Nothing from the private side is stored.
- States: Default, Search results, Two facts disagree, Correct (Dialog), Delete (Dialog), Add with file upload (Dialog), Empty.
- System Additions: MemoryRow (text, source line, kind Tag, Menu), FileDrop.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R7-Memory` | Owner · Agents · Memory · Default | step | [R7-Memory.jpg](../screenshots/part1/R7-Memory.jpg) |
| `R7-Memory-Search` | Owner · Agents · Memory · Search results | state | [R7-Memory-Search.jpg](../screenshots/part1/R7-Memory-Search.jpg) |
| `R7-Memory-Empty` | Owner · Agents · Memory · Empty | state | [R7-Memory-Empty.jpg](../screenshots/part1/R7-Memory-Empty.jpg) |
| `R7-Memory-Conflict` | Owner · Agents · Memory · Two facts that disagree | step | [R7-Memory-Conflict.jpg](../screenshots/part1/R7-Memory-Conflict.jpg) |
| `R7-Memory-Correct` | Owner · Agents · Memory · Correct | step | [R7-Memory-Correct.jpg](../screenshots/part1/R7-Memory-Correct.jpg) |
| `R7-Memory-Delete` | Owner · Agents · Memory · Delete, confirm | state | [R7-Memory-Delete.jpg](../screenshots/part1/R7-Memory-Delete.jpg) |
| `R7-Memory-Add` | Owner · Agents · Memory · Add a file | step | [R7-Memory-Add.jpg](../screenshots/part1/R7-Memory-Add.jpg) |
