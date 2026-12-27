# 4 From idea to live business

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Idea to business · Idea factory and one idea

**Flow**

```
/ideas → /ideas/:id → Start it → /ideas/:id/start
(Not now → dialog → saved for later) (No → reason → declined, remembered) (too little evidence → Start it anyway) (Where the agents look → dialog → saved) (source stopped → See the sources)
```

**Handoff notes**

- Routes: /ideas, /ideas/:id
- Data: GET /ideas → {belt[5], ideas[]:{id, score, title, status, turn}, groups[], team[], sources[]:{name, state}}. GET /ideas/:id → {quotes[]:{text, source, url, date}, whoPays, scores:{pain, reach}, counter, reach[], ifStarted, dropped[]}
- Actions: POST /ideas/:id/start. POST /ideas/:id/later {when, why}. POST /ideas/:id/no {reason} writes a lesson.
- Rule: the owner can start a strong idea at once. Validation informs and never blocks.
- States: Default, Nothing new, A source stopped, Sources (Dialog), One idea, Too little evidence, Not now (Dialog), No (Dialog), Saved for later (Toast), Declined (Toast).
- A11y: IdeaBelt reads as a list with counts. The pink step has the words "For you to decide".

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R4-Ideas` | Owner · Idea to business · Idea factory · Default | step | [R4-Ideas.jpg](../screenshots/part1/R4-Ideas.jpg) |
| `R4-Ideas-Nothing` | Owner · Idea to business · Idea factory · Nothing new | state | [R4-Ideas-Nothing.jpg](../screenshots/part1/R4-Ideas-Nothing.jpg) |
| `R4-Ideas-Stopped` | Owner · Idea to business · Idea factory · A source stopped working | state | [R4-Ideas-Stopped.jpg](../screenshots/part1/R4-Ideas-Stopped.jpg) |
| `R4-Ideas-Sources` | Owner · Idea to business · Idea factory · Where the agents look | step | [R4-Ideas-Sources.jpg](../screenshots/part1/R4-Ideas-Sources.jpg) |
| `R4-Idea` | Owner · Idea to business · One idea · Default | step | [R4-Idea.jpg](../screenshots/part1/R4-Idea.jpg) |
| `R4-Idea-Thin` | Owner · Idea to business · One idea · Too little evidence | state | [R4-Idea-Thin.jpg](../screenshots/part1/R4-Idea-Thin.jpg) |
| `R4-Idea-NotNow` | Owner · Idea to business · One idea · Not now | step | [R4-Idea-NotNow.jpg](../screenshots/part1/R4-Idea-NotNow.jpg) |
| `R4-Ideas-Later` | Owner · Idea to business · One idea · Saved for later | state | [R4-Ideas-Later.jpg](../screenshots/part1/R4-Ideas-Later.jpg) |
| `R4-Idea-No` | Owner · Idea to business · One idea · No, with a reason | step | [R4-Idea-No.jpg](../screenshots/part1/R4-Idea-No.jpg) |
| `R4-Ideas-Declined` | Owner · Idea to business · One idea · Declined | state | [R4-Ideas-Declined.jpg](../screenshots/part1/R4-Ideas-Declined.jpg) |

## Owner · Idea to business · Start and validate

**Flow**

```
/ideas/:id → /ideas/:id/start → Start → started, building appears in Production → /business/:id/validation → Go on → design and build
(missing answer → inline error) (Save for later → saved) (behind plan → /keep-or-drop) (target reached) (a talk → notes, dialog)
```

**Handoff notes**

- Routes: /ideas/:id/start, /business/:id/validation
- Data: POST /businesses {ideaId, name, industry, goal, team[], budget} → 201. Validation: GET /businesses/:id/validation → {talks:{held, target 15}, paid:{count, target 3}, day:{now, of 28}, quotes[]:{text, who, date, talkId}}
- Validation: the goal field is required, error shown at the field on blur and on submit, focus moves to it.
- Rule: validation and building run at the same time. No state of validation disables a build control.
- States: Form, Missing answer, Saved for later (Toast), Started (Toast, stage 1), On plan, Behind plan, Target reached, One talk (Dialog).
- A11y: Slider has a visible value and a hint. Meters carry their numbers as text.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R4-Start` | Owner · Idea to business · Start a business · Form | step | [R4-Start.jpg](../screenshots/part1/R4-Start.jpg) |
| `R4-Start-Missing` | Owner · Idea to business · Start a business · Missing answer | state | [R4-Start-Missing.jpg](../screenshots/part1/R4-Start-Missing.jpg) |
| `R4-Start-Saved` | Owner · Idea to business · Start a business · Saved for later | state | [R4-Start-Saved.jpg](../screenshots/part1/R4-Start-Saved.jpg) |
| `R4-Started` | Owner · Idea to business · Start a business · Started | step | [R4-Started.jpg](../screenshots/part1/R4-Started.jpg) |
| `R4-Validation` | Owner · Idea to business · Validation · On plan | step | [R4-Validation.jpg](../screenshots/part1/R4-Validation.jpg) |
| `R4-Validation-Behind` | Owner · Idea to business · Validation · Behind plan | state | [R4-Validation-Behind.jpg](../screenshots/part1/R4-Validation-Behind.jpg) |
| `R4-Validation-Reached` | Owner · Idea to business · Validation · Target reached | state | [R4-Validation-Reached.jpg](../screenshots/part1/R4-Validation-Reached.jpg) |
| `R4-Talk` | Owner · Idea to business · Validation · Read a talk | step | [R4-Talk.jpg](../screenshots/part1/R4-Talk.jpg) |

## Owner · Idea to business · Design, build and the app stores

**Flow**

```
/business/:id/build → Try it (link out) → Ask for changes → sent
(build failed → task) (waiting for you → yes) (/business/:id/store → Approve text, Approve pictures → approved) (rejected by the store → reason and fix)
```

**Handoff notes**

- Routes: /business/:id/build, /business/:id/store
- Data: build → {brief[], screens[]:{title, state, imageUrl}, dev[], qa[], tryUrl, lastBuild:{state, at}}. store → {items[]:{title, owner, state, needsOwner}, text, pictures[], stores[]:{name, state, reason?}}
- Actions: POST /store/:id/approve {part:text|pictures}. Publishing to a store is publishing: it always waits for the owner.
- Store rejection: show the reason in the store's words, then the fix and who does it.
- States: Default, Build failed, Waiting for the owner, Ask for changes (Dialog), Asked (Toast), Checklist, Approved, Rejected by the store.
- Screens are picture slots here. Drop the real designs on them.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R4-Build` | Owner · Idea to business · Design and build · Default | step | [R4-Build.jpg](../screenshots/part1/R4-Build.jpg) |
| `R4-Build-Failed` | Owner · Idea to business · Design and build · Build failed | state | [R4-Build-Failed.jpg](../screenshots/part1/R4-Build-Failed.jpg) |
| `R4-Build-Waiting` | Owner · Idea to business · Design and build · Waiting for the owner | state | [R4-Build-Waiting.jpg](../screenshots/part1/R4-Build-Waiting.jpg) |
| `R4-Build-Changes` | Owner · Idea to business · Design and build · Ask for changes | step | [R4-Build-Changes.jpg](../screenshots/part1/R4-Build-Changes.jpg) |
| `R4-Build-Asked` | Owner · Idea to business · Design and build · Changes asked | state | [R4-Build-Asked.jpg](../screenshots/part1/R4-Build-Asked.jpg) |
| `R4-Build-Brief` | Owner · Idea to business · Design and build · Brief stage, no screens yet | step | [R4-Build-Brief.jpg](../screenshots/part1/R4-Build-Brief.jpg) |
| `R4-Store-Loading` | Owner · Idea to business · App store checklist · Loading | state | [R4-Store-Loading.jpg](../screenshots/part1/R4-Store-Loading.jpg) |
| `R4-Store` | Owner · Idea to business · App store checklist · Default | step | [R4-Store.jpg](../screenshots/part1/R4-Store.jpg) |
| `R4-Store-Approved` | Owner · Idea to business · App store checklist · Approved | state | [R4-Store-Approved.jpg](../screenshots/part1/R4-Store-Approved.jpg) |
| `R4-Store-Rejected` | Owner · Idea to business · App store checklist · Rejected by the store | state | [R4-Store-Rejected.jpg](../screenshots/part1/R4-Store-Rejected.jpg) |

## Owner · Idea to business · R&D lab

**Flow**

```
/lab → Try it → trial running, with Undo (a suggestion that needs a sign-in: Try it → sign in on its own page → trial running)
(Save → comes back in a month) (No → reason → declined, remembered) (test finished → Use it this way) (no suggestions → Ask the lab)
```

**Handoff notes**

- Route: /lab
- Data: GET /lab → {suggestions[]:{kind, title, problem, gives, cost, you, agent, trial, state:null|try|save|no, reason?}, tests[]:{title, now, of, ends}, declined[], adopted}
- Actions: PATCH /lab/suggestions/:id {state, reason}. "Try it" never signs up or pays by itself: where a sign-in or a payment is needed the next step is a Question.
- States: Default, Tried, Declined with a reason, Test finished, No suggestions.
- A11y: a suggestion never looks done. The trial text replaces the facts only after the yes.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R4-Lab` | Owner · Idea to business · R&D lab · Default | step | [R4-Lab.jpg](../screenshots/part1/R4-Lab.jpg) |
| `R4-Lab-SignIn` | Owner · Idea to business · R&D lab · Try it, sign in first | state | [R4-Lab-SignIn.jpg](../screenshots/part1/R4-Lab-SignIn.jpg) |
| `R4-Lab-Tried` | Owner · Idea to business · R&D lab · Trying one | state | [R4-Lab-Tried.jpg](../screenshots/part1/R4-Lab-Tried.jpg) |
| `R4-Lab-Saved` | Owner · Idea to business · R&D lab · Saved for later | state | [R4-Lab-Saved.jpg](../screenshots/part1/R4-Lab-Saved.jpg) |
| `R4-Lab-Declined` | Owner · Idea to business · R&D lab · Declined, with why | state | [R4-Lab-Declined.jpg](../screenshots/part1/R4-Lab-Declined.jpg) |
| `R4-Lab-Finished` | Owner · Idea to business · R&D lab · Test finished | step | [R4-Lab-Finished.jpg](../screenshots/part1/R4-Lab-Finished.jpg) |
| `R4-Lab-None` | Owner · Idea to business · R&D lab · No suggestions | state | [R4-Lab-None.jpg](../screenshots/part1/R4-Lab-None.jpg) |
