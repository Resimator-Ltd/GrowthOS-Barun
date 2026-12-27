# 1 Overview and inbox

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Morning · Overview

**Flow**

```
/overview (08:55) → /call/morning → /overview (10:15) → /inbox/:id → /overview (one fewer waiting)
(/overview → /numbers) (/overview → /keep-or-drop → confirm → undo) (/overview → /calendar) (/overview → /lab)
```

**Handoff notes**

- Route: /overview
- Data: GET /overview → {money:{in,out,profit}, keyNumbers[4], bestWorst[4], decisions[], businesses[], agenda[], todos[], activity[], suggestions[]}
- Freshness: every figure carries updatedAt. Older than 15 minutes shows Banner tone offline with "Showing what we knew at HH:MM".
- Primary action: the pink button of the first Question. Money, publishing, messages and trades always open a confirm.
- Layout: Sidebar (rail 204), Panel go-screen with go-withside (main, side 328). Below bp-lg 1181 the side column drops under main. Below bp-md 821 the Sidebar becomes TabBar.
- Order answers the first-minute questions: 1 Waiting for you, 2 key numbers, best and worst, keep or drop, 3 Happening now.
- States: Before the call, Default, After an answer, First day, Loading (Skeleton in the final layout), Connection lost, Nothing waiting, Night.
- A11y: one h1, sections are h2. Tab order: menu, header, question buttons, key numbers, table rows, side column. Cmd or Ctrl and K opens CommandMenu. Pink always has words on it.

**UX suggestion**

Original (picture 01): "Drop Route day?" sits under two number strips, and what agents do now is only on the Map.
Suggested, and drawn here: "Waiting for you" is the first section and "Happening now" joins the side column, so the three first-minute questions are answered top to bottom without opening another page. The fourth key number becomes AI spend against the limit, because the count of decisions now has its own section.
Trade-off: the money strips start about 220 px lower.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R1-Overview-Before` | Owner · Morning · Overview · Before the call | step | [R1-Overview-Before.jpg](../screenshots/part1/R1-Overview-Before.jpg) |
| `R1-Overview` | Owner · Morning · Overview · Default | step | [R1-Overview.jpg](../screenshots/part1/R1-Overview.jpg) |
| `R1-Overview-After` | Owner · Morning · Overview · After an answer | step | [R1-Overview-After.jpg](../screenshots/part1/R1-Overview-After.jpg) |
| `R1-Overview-FirstDay` | Owner · Morning · Overview · First day | step | [R1-Overview-FirstDay.jpg](../screenshots/part1/R1-Overview-FirstDay.jpg) |
| `R1-Overview-Loading` | Owner · Morning · Overview · Loading | state | [R1-Overview-Loading.jpg](../screenshots/part1/R1-Overview-Loading.jpg) |
| `R1-Overview-Offline` | Owner · Morning · Overview · Connection lost | step | [R1-Overview-Offline.jpg](../screenshots/part1/R1-Overview-Offline.jpg) |
| `R1-Overview-Clear` | Owner · Morning · Overview · Nothing waiting | step | [R1-Overview-Clear.jpg](../screenshots/part1/R1-Overview-Clear.jpg) |
| `R1-Overview-Night` | Owner · Morning · Overview · Night | step | [R1-Overview-Night.jpg](../screenshots/part1/R1-Overview-Night.jpg) |

## Owner · Morning · All key numbers

**Flow**

```
/overview → /numbers → number source (dialog) → /numbers
(/numbers?period=year → not enough data → 3 months) (old data → Try again)
```

**Handoff notes**

- Route: /numbers?period=month|quarter|year
- Data: GET /numbers → {figures[8]:{label,value,note,meter?,sourceId,updatedAt}, series[2], sources[]}
- Action: a Figure is a button. It opens the source Dialog. "Open Stripe" links out, Growth OS does not rebuild the tool.
- States: Default, Source (Dialog), Not enough data yet (EmptyState in the chart section only), Old data (Banner tone watch plus Health Watch on the row).
- Components: PageHeader, Tabs, FigureStrip, LineChart, Banner, Dialog, plain table (System Additions: DataTable).
- A11y: Tabs move with arrow keys. Dialog traps focus and closes on Esc. The table has th scope=col and scope=row.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R1-Numbers` | Owner · Morning · All key numbers · Default | step | [R1-Numbers.jpg](../screenshots/part1/R1-Numbers.jpg) |
| `R1-Numbers-Source` | Owner · Morning · All key numbers · Where a number comes from | step | [R1-Numbers-Source.jpg](../screenshots/part1/R1-Numbers-Source.jpg) |
| `R1-Numbers-Quarter` | Owner · Morning · All key numbers · 3 months | state | [R1-Numbers-Quarter.jpg](../screenshots/part1/R1-Numbers-Quarter.jpg) |
| `R1-Numbers-NoData` | Owner · Morning · All key numbers · Not enough data yet | step | [R1-Numbers-NoData.jpg](../screenshots/part1/R1-Numbers-NoData.jpg) |
| `R1-Numbers-Old` | Owner · Morning · All key numbers · Old data | state | [R1-Numbers-Old.jpg](../screenshots/part1/R1-Numbers-Old.jpg) |

## Owner · Keep or drop

**Flow**

```
/overview → /keep-or-drop/route-day → Drop it → confirm (dialog) → dropped, with Undo → undone
(Give it two weeks → /keep-or-drop/route-day?result=two-weeks) (Keep it → kept) (Cancel → /keep-or-drop/route-day)
```

**Handoff notes**

- Route: /keep-or-drop/:businessId
- Data: GET /businesses/compare?age=20 → {rows[]:{measure, values[4]}, burn[], suggestion:{agent, verdict, why}}
- Action: POST /businesses/:id/drop {confirm:true} → 200 {undoUntil}. Undo: POST /businesses/:id/restore within 7 days.
- Rule: closing a business is a danger Button inside a Dialog. The pink button only opens the Dialog.
- States: Compare, Confirm, Dropped (Results plus Toast with Undo), Undone (Toast), Two more weeks, Kept.
- A11y: Dialog focus starts on Cancel. Esc and a tap outside both cancel. Toast is role=status.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R1-KeepDrop` | Owner · Keep or drop · Compare · Default | step | [R1-KeepDrop.jpg](../screenshots/part1/R1-KeepDrop.jpg) |
| `R1-Drop-Confirm` | Owner · Keep or drop · Confirm · Dialog | step | [R1-Drop-Confirm.jpg](../screenshots/part1/R1-Drop-Confirm.jpg) |
| `R1-Drop-Done` | Owner · Keep or drop · Dropped · With undo | step | [R1-Drop-Done.jpg](../screenshots/part1/R1-Drop-Done.jpg) |
| `R1-Drop-Undone` | Owner · Keep or drop · Dropped · Undone | state | [R1-Drop-Undone.jpg](../screenshots/part1/R1-Drop-Undone.jpg) |
| `R1-Drop-TwoWeeks` | Owner · Keep or drop · Two more weeks | step | [R1-Drop-TwoWeeks.jpg](../screenshots/part1/R1-Drop-TwoWeeks.jpg) |
| `R1-Drop-Kept` | Owner · Keep or drop · Kept | state | [R1-Drop-Kept.jpg](../screenshots/part1/R1-Drop-Kept.jpg) |

## Owner · A question · Inbox

**Flow**

```
/inbox → answer in place → answered, with Undo → /inbox
(/inbox → Details → /inbox/:id) (/inbox?filter=money) (expired → /tasks/:id) (error → Try again → /inbox)
```

**Handoff notes**

- Route: /inbox?filter=all|money|start|access
- Data: GET /questions?state=open → [{id, agent:{name,role,face}, business, health, question, why, yes, no, later?, askedAt, expiresAt, ifNoAnswer}]
- Order: expiresAt ascending, then askedAt. Grouped under the business they belong to.
- Action: POST /questions/:id/answer {choice} is optimistic. The row becomes Question answered with Undo for 10 minutes. On failure the row comes back with Banner tone act.
- States: Default, Answered in place, Filtered, Expired, Empty, Loading, Error.
- System Additions: full-page inbox (QuestionRow = Health mark, Question wide, meta line).
- A11y: each question is a section with its h3. Keyboard: Tab to a question, Enter on the pink button answers. Undo is reachable from the Toast and from Answered today.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R1-Inbox` | Owner · A question · Inbox · Default | step | [R1-Inbox.jpg](../screenshots/part1/R1-Inbox.jpg) |
| `R1-Inbox-Answered` | Owner · A question · Inbox · Answered in place | step | [R1-Inbox-Answered.jpg](../screenshots/part1/R1-Inbox-Answered.jpg) |
| `R1-Inbox-Kept` | Owner · A question · Inbox · Answered no, in place | state | [R1-Inbox-Kept.jpg](../screenshots/part1/R1-Inbox-Kept.jpg) |
| `R1-Inbox-AnsweredPrice` | Owner · A question · Inbox · Another question answered | state | [R1-Inbox-AnsweredPrice.jpg](../screenshots/part1/R1-Inbox-AnsweredPrice.jpg) |
| `R1-Inbox-Filtered` | Owner · A question · Inbox · Filtered to money | state | [R1-Inbox-Filtered.jpg](../screenshots/part1/R1-Inbox-Filtered.jpg) |
| `R1-Inbox-Expired` | Owner · A question · Inbox · A question that expired | step | [R1-Inbox-Expired.jpg](../screenshots/part1/R1-Inbox-Expired.jpg) |
| `R1-Inbox-Service` | Owner · A question · Inbox · A new service among the questions | state | [R1-Inbox-Service.jpg](../screenshots/part1/R1-Inbox-Service.jpg) |
| `R1-Inbox-Empty` | Owner · A question · Inbox · Empty | step | [R1-Inbox-Empty.jpg](../screenshots/part1/R1-Inbox-Empty.jpg) |
| `R1-Inbox-Loading` | Owner · A question · Inbox · Loading | state | [R1-Inbox-Loading.jpg](../screenshots/part1/R1-Inbox-Loading.jpg) |
| `R1-Inbox-Error` | Owner · A question · Inbox · Error | state | [R1-Inbox-Error.jpg](../screenshots/part1/R1-Inbox-Error.jpg) |

## Owner · A question · One question

**Flow**

```
/inbox → /inbox/:id → answer → answered, with Undo → next question or /overview (one fewer waiting)
(Ask Clara → answer with steps → /inbox/:id) (Undo → /inbox/:id, undone) (failed to save → Send again → answered)
```

**Handoff notes**

- Route: /inbox/:questionId
- Data: GET /questions/:id → {question, agent, recommendation, why, proof[{label,url,updatedAt}], cost, ifNoAnswer, expiresAt, plan[], history[], talk[]}
- Action: POST /questions/:id/answer {choice, always:boolean}. "Always do this" stores a rule in Memory and is only offered for repeats, never for money above the limit, publishing, messages or trades.
- Ask back: POST /questions/:id/ask {text} streams TalkLine items, with step lines while the agent looks things up.
- States: Open, Asked back, Answered (Undo for 10 minutes), Undone, Failed to save, Next question.
- System Additions: open question (FactCard grid: why, cost, with no answer, answer by).
- A11y: the answer buttons come first in the tab order after the heading. The deadline is text, not colour.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R1-Question` | Owner · A question · One question · Open | step | [R1-Question.jpg](../screenshots/part1/R1-Question.jpg) |
| `R1-Question-AskBack` | Owner · A question · One question · Asked a question back | state | [R1-Question-AskBack.jpg](../screenshots/part1/R1-Question-AskBack.jpg) |
| `R1-Question-Answered` | Owner · A question · One question · Answered | step | [R1-Question-Answered.jpg](../screenshots/part1/R1-Question-Answered.jpg) |
| `R1-Question-Kept` | Owner · A question · One question · Answered no | state | [R1-Question-Kept.jpg](../screenshots/part1/R1-Question-Kept.jpg) |
| `R1-Question-Undone` | Owner · A question · One question · Undone | state | [R1-Question-Undone.jpg](../screenshots/part1/R1-Question-Undone.jpg) |
| `R1-Question-Failed` | Owner · A question · One question · Failed to save | state | [R1-Question-Failed.jpg](../screenshots/part1/R1-Question-Failed.jpg) |
| `R1-Question-Next` | Owner · A question · One question · Next question | step | [R1-Question-Next.jpg](../screenshots/part1/R1-Question-Next.jpg) |
