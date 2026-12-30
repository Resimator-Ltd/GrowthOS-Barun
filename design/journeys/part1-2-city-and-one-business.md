# 2 City and one business

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Step in · Map

**Flow**

```
/map (city) → place sign → /industry/:id → business tag → /business/:id
(/map?view=list) (city cannot load → list, with a banner) (sign → /ideas, /lab, /production, /private) (Ctrl K → command menu)
```

**Handoff notes**

- Route: /map?view=city|list
- Data: GET /map → {places[]:{id, kind, icon, name, count, note, businesses[]:{name, health, running, count}}, nextCall, decisions[], activity[]}
- City: a still picture here, a moving 3D scene in the product. PlaceSign sits at {left%, top%} of the scene and follows its building. Words only on signs and panels.
- Camera: city → district → building → call. Travel takes dur-travel 1.5 s, and jumps with reduced motion.
- Past ten businesses the far view shows only industry signs with counts. The list never hides anything.
- States: City day, City night, List, List with 11 businesses, City cannot load (list plus Banner), Loading (Loader "Opening your city").
- A11y: every sign is a button, and every place is also a row in the list. Health is a shape and a word.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Map-City` | Owner · Step in · Map · City, day | step | [R2-Map-City.jpg](../screenshots/part1/R2-Map-City.jpg) |
| `R2-Map-Night` | Owner · Step in · Map · City, night | state | [R2-Map-Night.jpg](../screenshots/part1/R2-Map-Night.jpg) |
| `R2-Map-List` | Owner · Step in · Map · List, 11 businesses | step | [R2-Map-List.jpg](../screenshots/part1/R2-Map-List.jpg) |
| `R2-Map-NoCity` | Owner · Step in · Map · City cannot load | step | [R2-Map-NoCity.jpg](../screenshots/part1/R2-Map-NoCity.jpg) |

## Owner · Step in · One industry

**Flow**

```
/map → /industry/finance-tech → business tag or card → /business/:id
(Whole city → /map) (one business only → suggestion to see ideas)
```

**Handoff notes**

- Route: /industry/:id
- Data: GET /industries/:id → {name, icon, totals:{leftOver, customers, agents}, businesses[]:BusinessCard, decisions[], activity[]}
- Camera level: district. BusinessTag over each building. Sidebar is tight (rail-tight 68) inside a place.
- States: Two businesses, One business only.
- A11y: BackLink first in the tab order. Tags and cards open the same business.

**Handoff notes, without the 3D scene**

- Frames: R2-Industry-Plain, R2-Industry-One-Plain. Build these until the 3D city exists.
- Route: /industry/:id. The same route and data as the 3D frames. No scene and no BusinessTag.
- Layout: one panel. On top the BackLink, the icon with the name, and the note. Under it two columns: the page, and a side column of var(--side).
- Page: FigureStrip, then Businesses (BusinessCard, two to a row), then Together (RankList) or the Banner "One business so far".
- Side column: In this industry (what waits for you), then Happening now (Activity).
- Actions: Whole city → /map?view=list. A card → /business/:id. A row under In this industry → /inbox/:id. See them → /ideas.
- Left out at first: the FigureStrip and Together go as whole sections, and BusinessCard is given no figure, figureNote or goal. Nothing else moves.
- States: Two businesses, One business only. The same two as with the scene.
- Keyboard: Tab goes BackLink, the cards from left to right, then the side column. Enter opens. Each card is one button.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Industry` | Owner · Step in · One industry · Two businesses | step | [R2-Industry.jpg](../screenshots/part1/R2-Industry.jpg) |
| `R2-Industry-One` | Owner · Step in · One industry · One business only | step | [R2-Industry-One.jpg](../screenshots/part1/R2-Industry-One.jpg) |
| `R2-Industry-Plain` | Owner · Step in · One industry · Two businesses, without the 3D scene | step | [R2-Industry-Plain.jpg](../screenshots/part1/R2-Industry-Plain.jpg) |
| `R2-Industry-One-Plain` | Owner · Step in · One industry · One business only, without the 3D scene | step | [R2-Industry-One-Plain.jpg](../screenshots/part1/R2-Industry-One-Plain.jpg) |

## Owner · Step in · One business, Now

**Flow**

```
/map → /business/:id (Now) → ask, or set the focus → focus set, with Undo
(agent row → /agent/:id) (camera button → call) (tabs → Plan and results, Product, Growth, Operations, Finance) (question → answered)
```

**Handoff notes**

- Route: /business/:id?tab=now
- Data: GET /businesses/:id → {name, industry, health, healthText, stage 1..7, agentsWorking, summary, figures[3], lastDecision, team[]:{name, role, face, task, state}, question?, talk:{topic, live, lines[]}}
- Live: talk and agent states arrive over a socket. One speech bubble at a time in a room.
- Ask or set the focus: AskBar. Ask → POST /businesses/:id/ask. Set the focus → POST /businesses/:id/focus {text}, returns the changed plan, Undo for 10 minutes.
- Camera level: building. NameTag follows each person. A waiting agent shows the pink square and the words "waiting for you".
- States: Good, Watch, Act, Paused, Typing a focus, Focus set.
- UX: the six tabs float over the room as one boxed Tabs bar, so the left panel keeps its width (picture 05 had two tabs in the panel).
- A11y: tabs use arrow keys. Each AgentRow is a button plus a call IconButton with its own label.

**Handoff notes, without the 3D scene**

- Frames: the seven that end in -Plain. Build these until the 3D office exists.
- Route: /business/:id?tab=now. The same route, data and live updates as the 3D frames. No room, no NameTag, no speech bubble: what agents say is in Talk.
- Layout: the header and the tabs bar are the ones of Plan and results (PageHeader, then Tabs, Health and StageBar), so changing the tab moves nothing. Under them two columns: the page, and a side column of var(--side).
- Side column, first block: what needs you. One of: the Question, For you to do (TodoList), the answered Question with Undo, or the Banner of a paused business. Then Talk.
- Pink is only on the yes of the Question, on an agent who waits for you, and on the counts in the menu.
- Page, top to bottom: summary beside the last decision, FigureStrip, the team (count, then AgentRow two to a row), AskBar, the buttons.
- Actions: yes, no or later on the Question → POST /questions/:id/answer. Open → the launch checks. An AgentRow → /agent/:id. Ask → POST /businesses/:id/ask. Set the focus → POST /businesses/:id/focus {text}, then the answered Question and a Toast, both with Undo for 10 minutes. Pause this business → Dialog. Pause it → POST /businesses/:id/pause. Start again → POST /businesses/:id/start. BackLink → /industry/:id, or /map?view=list when the industry has no page.
- Left out at first: the FigureStrip, the line with the team index and Performance, the call button of each AgentRow (give no onCall), and Call the whole team. Each is a block or a row of its own, so nothing else moves.
- States: Good, Watch, Act, Typing a focus, Focus set, Pause (Dialog), Paused.
- Keyboard: Tab goes BackLink, the tabs, the page from top to bottom, then the side column. The tabs use the arrow keys. Enter in the AskBar sends. The Dialog takes the focus, Escape closes it and pauses nothing, and the focus returns to Pause this business.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Biz-Now` | Owner · Step in · Business, Now · Good | step | [R2-Biz-Now.jpg](../screenshots/part1/R2-Biz-Now.jpg) |
| `R2-Biz-Watch` | Owner · Step in · Business, Now · Watch | state | [R2-Biz-Watch.jpg](../screenshots/part1/R2-Biz-Watch.jpg) |
| `R2-Biz-Act` | Owner · Step in · Business, Now · Act | state | [R2-Biz-Act.jpg](../screenshots/part1/R2-Biz-Act.jpg) |
| `R2-Biz-Focus` | Owner · Step in · Business, Now · Setting a new focus | step | [R2-Biz-Focus.jpg](../screenshots/part1/R2-Biz-Focus.jpg) |
| `R2-Biz-FocusSet` | Owner · Step in · Business, Now · Focus set | state | [R2-Biz-FocusSet.jpg](../screenshots/part1/R2-Biz-FocusSet.jpg) |
| `R2-Biz-PauseConfirm` | Owner · Step in · Business, Now · Pause, confirm | step | [R2-Biz-PauseConfirm.jpg](../screenshots/part1/R2-Biz-PauseConfirm.jpg) |
| `R2-Biz-Paused` | Owner · Step in · Business, Now · Paused | state | [R2-Biz-Paused.jpg](../screenshots/part1/R2-Biz-Paused.jpg) |
| `R2-Biz-Now-Plain` | Owner · Step in · Business, Now · Good, without the 3D scene | step | [R2-Biz-Now-Plain.jpg](../screenshots/part1/R2-Biz-Now-Plain.jpg) |
| `R2-Biz-Watch-Plain` | Owner · Step in · Business, Now · Watch, without the 3D scene | state | [R2-Biz-Watch-Plain.jpg](../screenshots/part1/R2-Biz-Watch-Plain.jpg) |
| `R2-Biz-Act-Plain` | Owner · Step in · Business, Now · Act, without the 3D scene | state | [R2-Biz-Act-Plain.jpg](../screenshots/part1/R2-Biz-Act-Plain.jpg) |
| `R2-Biz-Focus-Plain` | Owner · Step in · Business, Now · Setting a new focus, without the 3D scene | step | [R2-Biz-Focus-Plain.jpg](../screenshots/part1/R2-Biz-Focus-Plain.jpg) |
| `R2-Biz-FocusSet-Plain` | Owner · Step in · Business, Now · Focus set, without the 3D scene | state | [R2-Biz-FocusSet-Plain.jpg](../screenshots/part1/R2-Biz-FocusSet-Plain.jpg) |
| `R2-Biz-PauseConfirm-Plain` | Owner · Step in · Business, Now · Pause, confirm, without the 3D scene | step | [R2-Biz-PauseConfirm-Plain.jpg](../screenshots/part1/R2-Biz-PauseConfirm-Plain.jpg) |
| `R2-Biz-Paused-Plain` | Owner · Step in · Business, Now · Paused, without the 3D scene | state | [R2-Biz-Paused-Plain.jpg](../screenshots/part1/R2-Biz-Paused-Plain.jpg) |

## Owner · Step in · One business, the other tabs

**Flow**

```
/business/:id?tab=plan → task → /task/:id
(tab=product → Try it, links out) (tab=growth → page 5) (tab=ops) (tab=finance → /budgets) (Change the goal → dialog → saved)
```

**Handoff notes**

- Routes: /business/:id?tab=plan|product|growth|ops|finance
- Data: GET /businesses/:id/plan → {goal, teams[]:{name, goal, plan[], wins[], misses[]:{text, learned}}}. /product → {building[], shipped[]:{title, proof, taskId}, bugs}. /ops → {figures[4], threads[], quotes}. /finance → {figures[4], costs[], series, budgets[]}.
- Rule: Growth OS shows status and approvals and links out. It does not rebuild the code editor, the help desk or the ad manager.
- Rule: what went wrong gets the same room as what went well (Results).
- States: Plan, No plan yet, Change the goal (Dialog), Product, Operations, Operations before launch, Finance.
- A11y: the tabs bar keeps its place on every tab. Tables of money use real minus signs.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Biz-Plan` | Owner · Step in · Business, Plan and results · Default | step | [R2-Biz-Plan.jpg](../screenshots/part1/R2-Biz-Plan.jpg) |
| `R2-Biz-Goal` | Owner · Step in · Business, Plan and results · Change the goal | state | [R2-Biz-Goal.jpg](../screenshots/part1/R2-Biz-Goal.jpg) |
| `R2-Biz-NoPlan` | Owner · Step in · Business, Plan and results · No plan yet | state | [R2-Biz-NoPlan.jpg](../screenshots/part1/R2-Biz-NoPlan.jpg) |
| `R2-Biz-Product` | Owner · Step in · Business, Product · Default | step | [R2-Biz-Product.jpg](../screenshots/part1/R2-Biz-Product.jpg) |
| `R2-Biz-Ops` | Owner · Step in · Business, Operations · Default | step | [R2-Biz-Ops.jpg](../screenshots/part1/R2-Biz-Ops.jpg) |
| `R2-Biz-Ops-Before` | Owner · Step in · Business, Operations · Before launch | state | [R2-Biz-Ops-Before.jpg](../screenshots/part1/R2-Biz-Ops-Before.jpg) |
| `R2-Biz-Plan-Loading` | Owner · Step in · Business, Plan and results · Loading | state | [R2-Biz-Plan-Loading.jpg](../screenshots/part1/R2-Biz-Plan-Loading.jpg) |
| `R2-Biz-Product-Before` | Owner · Step in · Business, Product · Before the first build | state | [R2-Biz-Product-Before.jpg](../screenshots/part1/R2-Biz-Product-Before.jpg) |
| `R2-Biz-Finance` | Owner · Step in · Business, Finance · Default | step | [R2-Biz-Finance.jpg](../screenshots/part1/R2-Biz-Finance.jpg) |
| `R2-Biz-Finance-Before` | Owner · Step in · Business, Finance · Before launch | state | [R2-Biz-Finance-Before.jpg](../screenshots/part1/R2-Biz-Finance-Before.jpg) |

## Owner · Step in · One agent

**Flow**

```
/business/:id → /agent/:id → Ask, or Call
(More → Change permission → dialog → saved) (More → Pause → confirm → paused → Start again) (stuck → Sign in again → /access) (waiting → answer → answered)
(Models → a task → pick a model → Test it on 40 past ads → on trial → 15 minutes later: the test finished → Switch, or Keep) (Switch now → switched → Undo) (Models for every agent → /agents/models)
```

**Handoff notes**

- Route: /agent/:id
- Data: GET /agents/:id → {name, role, face, business, team, since, state, task:{id, title, startedAt}, results[4], costThisMonth, permission:suggest|ask|report|act, lessons[], tasks[]}
- Actions: PATCH /agents/:id {permission}. POST /agents/:id/pause, /resume.
- Permission is always shown in words, never as a number or an icon alone.
- Models: GET /agents/:id/models → [{task, model, backup, costThisMonth, personalData:boolean}]. GET /models?task= → [{id, name, provider, hostedInEU, allowed, why?, lastTest?:{good, of, speed, costAMonth}}]. POST /agents/:id/models/test {task, model} runs past work again and publishes nothing. PATCH /agents/:id/models {task, model, backup} takes effect at the agent's next task, and the old model becomes the backup.
- The Switch button after a test is pink (Button turn): it is a decision that waits for the owner.
- A task that is a decision can have a decision model (see Models): a language model researches and puts forward prospects, and a decision model, which writes no text, picks from the prospects alone and says how sure it is.
- States: Working, Waiting for you (Question on top), Stuck (Banner tone act with the one thing to do), Paused (Banner tone watch), Change permission (Dialog), Pause (Dialog), Change the model (Dialog, one for each task), A model on trial, The model test finished, Model switched (Toast with Undo).
- System Additions: Model picker (16).
- Model names, prices and hosting are examples. The live list comes from the providers connected in Costs and access.
- A11y: Menu opens with Enter and moves with arrows. RadioGroup is a fieldset with a legend.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Agent` | Owner · Step in · One agent · Working | step | [R2-Agent.jpg](../screenshots/part1/R2-Agent.jpg) |
| `R2-Agent-Waiting` | Owner · Step in · One agent · Waiting for you | state | [R2-Agent-Waiting.jpg](../screenshots/part1/R2-Agent-Waiting.jpg) |
| `R2-Agent-Stuck` | Owner · Step in · One agent · Stuck | state | [R2-Agent-Stuck.jpg](../screenshots/part1/R2-Agent-Stuck.jpg) |
| `R2-Agent-Permission` | Owner · Step in · One agent · Change permission | step | [R2-Agent-Permission.jpg](../screenshots/part1/R2-Agent-Permission.jpg) |
| `R2-Agent-PauseConfirm` | Owner · Step in · One agent · Pause, confirm | step | [R2-Agent-PauseConfirm.jpg](../screenshots/part1/R2-Agent-PauseConfirm.jpg) |
| `R2-Agent-Paused` | Owner · Step in · One agent · Paused | state | [R2-Agent-Paused.jpg](../screenshots/part1/R2-Agent-Paused.jpg) |
| `R2-Agent-Model` | Owner · Step in · One agent · Change the model for a task | step | [R2-Agent-Model.jpg](../screenshots/part1/R2-Agent-Model.jpg) |
| `R2-Agent-Model-2` | Owner · Step in · One agent · Change the model, second task | state | [R2-Agent-Model-2.jpg](../screenshots/part1/R2-Agent-Model-2.jpg) |
| `R2-Agent-Model-Pair` | Owner · Step in · One agent · A decision model for one decision | state | [R2-Agent-Model-Pair.jpg](../screenshots/part1/R2-Agent-Model-Pair.jpg) |
| `R2-Agent-Model-Testing` | Owner · Step in · One agent · A model on trial | step | [R2-Agent-Model-Testing.jpg](../screenshots/part1/R2-Agent-Model-Testing.jpg) |
| `R2-Agent-Model-Result` | Owner · Step in · One agent · The model test finished | state | [R2-Agent-Model-Result.jpg](../screenshots/part1/R2-Agent-Model-Result.jpg) |
| `R2-Agent-Model-Switched` | Owner · Step in · One agent · Model switched | step | [R2-Agent-Model-Switched.jpg](../screenshots/part1/R2-Agent-Model-Switched.jpg) |

## Owner · Step in · One task

**Flow**

```
/business/:id → /task/:id (running) → done, with proof → Open the proof
(Send it back → dialog → sent back → running) (Do this differently next time → dialog → lesson saved, in Memory) (failed → Let Erik try again → running)
```

**Handoff notes**

- Route: /task/:id
- Data: GET /tasks/:id → {title, state:running|done|failed|sentBack, agent, checker, why, steps[]:{text, who, state}, proof[]:{kind:number|link|picture, value, url?}, cost:{ai, minutes}}
- Rule: state done requires at least one proof item. The API refuses done without it.
- Actions: POST /tasks/:id/send-back {text}. POST /lessons {text, scope:agent|business|role} writes to Memory and shows in the agent profile.
- States: Running, Done, Failed, Sent back, Send it back (Dialog), Lesson (Dialog), Lesson saved (Toast).
- A11y: the picture proof needs alt text from the agent. Steps are a list, the current one is marked in words ("doing now").

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R2-Task` | Owner · Step in · One task · Running | step | [R2-Task.jpg](../screenshots/part1/R2-Task.jpg) |
| `R2-Task-Failed` | Owner · Step in · One task · Failed | state | [R2-Task-Failed.jpg](../screenshots/part1/R2-Task-Failed.jpg) |
| `R2-Task-Done` | Owner · Step in · One task · Done, with proof | step | [R2-Task-Done.jpg](../screenshots/part1/R2-Task-Done.jpg) |
| `R2-Task-SendBack` | Owner · Step in · One task · Send it back | step | [R2-Task-SendBack.jpg](../screenshots/part1/R2-Task-SendBack.jpg) |
| `R2-Task-SentBack` | Owner · Step in · One task · Sent back | state | [R2-Task-SentBack.jpg](../screenshots/part1/R2-Task-SentBack.jpg) |
| `R2-Task-Lesson` | Owner · Step in · One task · Do this differently next time | step | [R2-Task-Lesson.jpg](../screenshots/part1/R2-Task-Lesson.jpg) |
| `R2-Task-LessonSaved` | Owner · Step in · One task · Lesson saved | state | [R2-Task-LessonSaved.jpg](../screenshots/part1/R2-Task-LessonSaved.jpg) |
