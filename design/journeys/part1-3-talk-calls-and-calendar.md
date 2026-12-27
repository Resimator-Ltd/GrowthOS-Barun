# 3 Talk, calls and calendar

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Step in · Ask an agent or the Chief

**Flow**

```
/ask → send → looking it up, step by step → answer with sources → Turn this into a task → task or question created
(does not know → Let Sofia ask → task) (needs access → Open the private side) (Call Victoria → call)
```

**Handoff notes**

- Route: /ask?to=best|agentId
- Data: POST /ask {text, to} streams TalkLine: {name, role, face, text, time, step?}. Step lines show the three dots while the agent looks.
- Answer: {text, sources[]:{label, url, updatedAt}}. Every number names its source and time.
- Turn into a task: POST /tasks {fromAnswerId}. If the task moves money, publishes, writes to real people or trades, it becomes a Question first.
- States: Empty, Looking, Answer with sources, Task created, Does not know, Needs access.
- Rule: an agent that does not know says so and offers a way to find out. It never invents a number.
- A11y: the talk is aria-live polite. AskBar submits with Enter. Suggestions are buttons.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R3-Ask` | Owner · Step in · Ask · Empty | step | [R3-Ask.jpg](../screenshots/part1/R3-Ask.jpg) |
| `R3-Ask-Looking` | Owner · Step in · Ask · Looking it up | step | [R3-Ask-Looking.jpg](../screenshots/part1/R3-Ask-Looking.jpg) |
| `R3-Ask-Answer` | Owner · Step in · Ask · Answer with sources | step | [R3-Ask-Answer.jpg](../screenshots/part1/R3-Ask-Answer.jpg) |
| `R3-Ask-Unknown` | Owner · Step in · Ask · Does not know | state | [R3-Ask-Unknown.jpg](../screenshots/part1/R3-Ask-Unknown.jpg) |
| `R3-Ask-Access` | Owner · Step in · Ask · Needs access | state | [R3-Ask-Access.jpg](../screenshots/part1/R3-Ask-Access.jpg) |
| `R3-Ask-Task` | Owner · Step in · Ask · Turned into a task | step | [R3-Ask-Task.jpg](../screenshots/part1/R3-Ask-Task.jpg) |

## Owner · Step in · Video call with one agent

**Flow**

```
Join or camera button → connecting → live call → End call → what was decided
(voice fails → the call goes on in text → Try voice again) (camera off) (type instead of speaking)
```

**Handoff notes**

- Route: /call/:agentId
- Live: WebRTC audio, captions as text. POST /calls → {id}. Lines arrive as TalkLine. The first line of a first call says that this is an AI agent.
- Controls: Voice on or off, Camera on or off, End call (danger). The text field always works, so the call never depends on voice.
- After: GET /calls/:id/summary → {decisions[], plan[], waiting[], transcriptId}.
- Rule: a decision about money or publishing made by voice still needs a tap (see the morning call).
- States: Connecting (Loader), Live, Voice failed (Banner, text goes on), Camera off, Ended.
- The blur behind the person is the only blur in the product. Here the stage is plain air with the Face.
- A11y: captions are always on. Buttons have aria-pressed. Esc does not end a call.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R3-Call-Connecting` | Owner · Step in · Call with one agent · Connecting | step | [R3-Call-Connecting.jpg](../screenshots/part1/R3-Call-Connecting.jpg) |
| `R3-Call` | Owner · Step in · Call with one agent · Live | step | [R3-Call.jpg](../screenshots/part1/R3-Call.jpg) |
| `R3-Call-VoiceFailed` | Owner · Step in · Call with one agent · Voice failed | state | [R3-Call-VoiceFailed.jpg](../screenshots/part1/R3-Call-VoiceFailed.jpg) |
| `R3-Call-CameraOff` | Owner · Step in · Call with one agent · Camera off | state | [R3-Call-CameraOff.jpg](../screenshots/part1/R3-Call-CameraOff.jpg) |
| `R3-Call-Ended` | Owner · Step in · Call with one agent · Ended | step | [R3-Call-Ended.jpg](../screenshots/part1/R3-Call-Ended.jpg) |

## Owner · Morning · Morning call with all managers

**Flow**

```
/overview (08:55) → Join → opening → each business: urgent, wins, losses, needs → closing → End → after the call → Send to the calendar
(spoken decision → repeated back → yes) (money or publishing → needs a tap) (someone missing → Chief reads the note) (Skip, Ask one manager) (voice fails → text version)
```

**Handoff notes**

- Route: /call/morning
- Data: GET /calls/morning/today → {agenda[5], managers[12], perBusiness[]:{urgent, wins[], losses[], needs}}
- Decisions: every spoken decision is repeated back as a Question. Voice "yes" settles it, except money, publishing, messages to real people and trades: those show the pink button and wait for a tap.
- After: GET /calls/:id/summary. PATCH /decisions/:id {text} corrects one and tells the agents. POST /calendar/notes sends the summary to the day.
- Text version: the same content as a page when voice fails or the owner prefers reading. Questions are answered in place.
- States: Opening, One business, Decision repeated back, Needs a tap, Someone missing, Closing, After the call, Correct (Dialog), Corrected, Sent (Toast), Text version.
- A11y: the speaker is named in text, not only highlighted. Captions always on.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R3-Morning-Opening` | Owner · Morning · Morning call · Opening | step | [R3-Morning-Opening.jpg](../screenshots/part1/R3-Morning-Opening.jpg) |
| `R3-Morning-Business` | Owner · Morning · Morning call · One business | step | [R3-Morning-Business.jpg](../screenshots/part1/R3-Morning-Business.jpg) |
| `R3-Morning-Tap` | Owner · Morning · Morning call · Money needs a tap | step | [R3-Morning-Tap.jpg](../screenshots/part1/R3-Morning-Tap.jpg) |
| `R3-Morning-Missing` | Owner · Morning · Morning call · Someone missing | step | [R3-Morning-Missing.jpg](../screenshots/part1/R3-Morning-Missing.jpg) |
| `R3-Morning-Decision` | Owner · Morning · Morning call · Decision repeated back | step | [R3-Morning-Decision.jpg](../screenshots/part1/R3-Morning-Decision.jpg) |
| `R3-Morning-Closing` | Owner · Morning · Morning call · Closing | step | [R3-Morning-Closing.jpg](../screenshots/part1/R3-Morning-Closing.jpg) |
| `R3-After` | Owner · Morning · After the call · Default | step | [R3-After.jpg](../screenshots/part1/R3-After.jpg) |
| `R3-After-Correct` | Owner · Morning · After the call · Correct a decision | state | [R3-After-Correct.jpg](../screenshots/part1/R3-After-Correct.jpg) |
| `R3-After-Corrected` | Owner · Morning · After the call · Corrected | state | [R3-After-Corrected.jpg](../screenshots/part1/R3-After-Corrected.jpg) |
| `R3-After-Sent` | Owner · Morning · After the call · Sent to the calendar | step | [R3-After-Sent.jpg](../screenshots/part1/R3-After-Sent.jpg) |
| `R3-After-Text` | Owner · Morning · After the call · Text version | state | [R3-After-Text.jpg](../screenshots/part1/R3-After-Text.jpg) |

## Owner · Morning · Calendar

**Flow**

```
/calendar?view=day → Join → call
(Week) (Add → dialog → added) (earlier → past day → notes of calls) (later → empty day) (overlap → Move the call) (Change the time of the morning call → dialog)
```

**Handoff notes**

- Route: /calendar?view=day|week&date=YYYY-MM-DD
- Data: GET /calendar?from&to → events[]:{kind:call|meeting|event|deadline, title, start, minutes, who?, face?, note?, past}. Calls are brand, deadlines have an ink edge, past is quiet.
- Actions: POST /calendar/events. PATCH /calendar/events/:id {start}. PATCH /settings/morning-call {time, days}.
- Overlap: detected on the server, shown as Banner tone watch with one suggested fix.
- States: Day, Week, Add (Dialog), Added (Toast), Overlap, Past day, Empty day, Change the call time (Dialog).
- System Additions: WeekGrid (seven columns of CalendarEvent).
- A11y: the current time is text ("10:15"), not only a line. Today is solid ink in the week view.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R3-Calendar-Day` | Owner · Morning · Calendar · Day | step | [R3-Calendar-Day.jpg](../screenshots/part1/R3-Calendar-Day.jpg) |
| `R3-Calendar-Overlap` | Owner · Morning · Calendar · Overlap | state | [R3-Calendar-Overlap.jpg](../screenshots/part1/R3-Calendar-Overlap.jpg) |
| `R3-Calendar-Week` | Owner · Morning · Calendar · Week | step | [R3-Calendar-Week.jpg](../screenshots/part1/R3-Calendar-Week.jpg) |
| `R3-Calendar-Add` | Owner · Morning · Calendar · Add | step | [R3-Calendar-Add.jpg](../screenshots/part1/R3-Calendar-Add.jpg) |
| `R3-Calendar-Added` | Owner · Morning · Calendar · Added | state | [R3-Calendar-Added.jpg](../screenshots/part1/R3-Calendar-Added.jpg) |
| `R3-Calendar-Past` | Owner · Morning · Calendar · Past day | step | [R3-Calendar-Past.jpg](../screenshots/part1/R3-Calendar-Past.jpg) |
| `R3-Calendar-Empty` | Owner · Morning · Calendar · Empty day | state | [R3-Calendar-Empty.jpg](../screenshots/part1/R3-Calendar-Empty.jpg) |
| `R3-Calendar-CallTime` | Owner · Morning · Calendar · Change the call time | step | [R3-Calendar-CallTime.jpg](../screenshots/part1/R3-Calendar-CallTime.jpg) |
