# 9 The private side

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Private · Home

**Flow**

```
/private → a reply, a post or a video waiting → its page → yes → done, with Undo
(first day → Connect your email) (nothing waiting) (connection lost → Try again) (Visit the house → the city)
```

**Handoff notes**

- Route: /private. Visible to the owner only. Nothing here appears in Overview, the business lists, the inbox or the morning call. Only the count shows in the menu.
- Data: GET /private → {waiting:{replies, posts, videos}, brief, ideas[], draft, channels[3], mail, team[4]}
- Rule: every reply, post and video needs its own yes. A yes counts once. "Always do this" does not exist here.
- Components: PrivateScreen example, NewsBrief, MailSummary, IdeaPicker, ContentDraft, Storyboard, ChannelCard, AgentRow.
- States: Default, First day, Nothing waiting, Connection lost, Night.
- Brief times follow the city: 08:00, 13:00 and 19:00 (the plan said 7:30, 13:00 and 20:30).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-Private-Home` | Owner · Private · Home · Default | step | [R9-Private-Home.jpg](../screenshots/part1/R9-Private-Home.jpg) |
| `R9-Private-Night` | Owner · Private · Home · Night | state | [R9-Private-Night.jpg](../screenshots/part1/R9-Private-Night.jpg) |
| `R9-Private-First` | Owner · Private · Home · First day | step | [R9-Private-First.jpg](../screenshots/part1/R9-Private-First.jpg) |
| `R9-Private-Clear` | Owner · Private · Home · Nothing waiting | state | [R9-Private-Clear.jpg](../screenshots/part1/R9-Private-Clear.jpg) |
| `R9-Private-Offline` | Owner · Private · Home · Connection lost | state | [R9-Private-Offline.jpg](../screenshots/part1/R9-Private-Offline.jpg) |

## Owner · Private · News brief

**Flow**

```
/private/news → Listen → listening → Stop
(an item → its sources → More or Less like this → saved) (afternoon or evening not ready yet → morning brief) (a source is missing → sources)
```

**Handoff notes**

- Route: /private/news?slot=morning|afternoon|evening
- Data: GET /private/news/:slot → {lead, when, groups[]:{title, items[]:{title, why, sources, urls[]}}, ready}
- Actions: POST /private/news/tune {topic, more|less}. Listen plays text to speech in the page and stops on leaving.
- States: Default, Listening, Sources of one item (Dialog), Tuned (Toast), Not ready yet, A source is missing.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-News` | Owner · Private · News brief · Default | step | [R9-News.jpg](../screenshots/part1/R9-News.jpg) |
| `R9-News-Listening` | Owner · Private · News brief · Listening | state | [R9-News-Listening.jpg](../screenshots/part1/R9-News-Listening.jpg) |
| `R9-News-Source` | Owner · Private · News brief · Sources of one item | step | [R9-News-Source.jpg](../screenshots/part1/R9-News-Source.jpg) |
| `R9-News-Tuned` | Owner · Private · News brief · More or less of this | state | [R9-News-Tuned.jpg](../screenshots/part1/R9-News-Tuned.jpg) |
| `R9-News-NotReady` | Owner · Private · News brief · Not ready yet | step | [R9-News-NotReady.jpg](../screenshots/part1/R9-News-NotReady.jpg) |
| `R9-News-Missing` | Owner · Private · News brief · A source is missing | state | [R9-News-Missing.jpg](../screenshots/part1/R9-News-Missing.jpg) |

## Owner · Private · Email

**Flow**

```
/private/email → open one → edit the drafted reply → Send reply → sent, with Undo
(No reply → stays in your inbox) (nothing to answer) (sending failed → Send again)
```

**Handoff notes**

- Route: /private/email
- Data: GET /private/mail → {waiting[]:{id, from, about, reply}, know[], rest}
- Actions: POST /private/mail/:id/send {text}, only from a tap. POST /private/mail/:id/skip. Undo holds the reply for 30 seconds.
- States: Default (one open, with its editable reply), Sent, Nothing to answer, Sending failed.
- Component: MailSummary does the open, edit, send and undo states itself.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-Email` | Owner · Private · Email · Default | step | [R9-Email.jpg](../screenshots/part1/R9-Email.jpg) |
| `R9-Email-Sent` | Owner · Private · Email · Reply sent | state | [R9-Email-Sent.jpg](../screenshots/part1/R9-Email-Sent.jpg) |
| `R9-Email-Empty` | Owner · Private · Email · Nothing to answer | step | [R9-Email-Empty.jpg](../screenshots/part1/R9-Email-Empty.jpg) |
| `R9-Email-Skipped` | Owner · Private · Email · No reply | state | [R9-Email-Skipped.jpg](../screenshots/part1/R9-Email-Skipped.jpg) |
| `R9-Email-Failed` | Owner · Private · Email · Sending failed | state | [R9-Email-Failed.jpg](../screenshots/part1/R9-Email-Failed.jpg) |

## Owner · Private · Content studio

**Flow**

```
/private/studio → pick an idea → pick a form → edit → yes for this form → planned, with Undo
(Use all formats) (Change it) (Not this one → dropped) (a video form → storyboard → Make this video → script and direction, with its cost → your yes → being made → final check) (no ideas yet) (post failed → Sign in again)
```

**Handoff notes**

- Route: /private/studio?idea=&format=
- Data: GET /private/ideas → ContentIdea[]. GET /private/drafts/:ideaId → {title, now, you, expected, formats[]:{id, name, icon, yes, text|frames, note, tall}}
- Actions: POST /private/drafts/:id/approve {format}. Each form has its own yes, named by its outcome ("Post on LinkedIn"). There is no standing rule.
- States: Default, A video form with its storyboard, Approved, Declined, No ideas yet, Post failed.
- Components: IdeaPicker, ContentDraft, Storyboard.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-Studio` | Owner · Private · Content studio · Default | step | [R9-Studio.jpg](../screenshots/part1/R9-Studio.jpg) |
| `R9-Studio-Video` | Owner · Private · Content studio · A video form | state | [R9-Studio-Video.jpg](../screenshots/part1/R9-Studio-Video.jpg) |
| `R9-Studio-X` | Owner · Private · Content studio · An X thread | state | [R9-Studio-X.jpg](../screenshots/part1/R9-Studio-X.jpg) |
| `R9-Studio-Short` | Owner · Private · Content studio · A short video form | state | [R9-Studio-Short.jpg](../screenshots/part1/R9-Studio-Short.jpg) |
| `R9-Studio-Approved` | Owner · Private · Content studio · Approved | step | [R9-Studio-Approved.jpg](../screenshots/part1/R9-Studio-Approved.jpg) |
| `R9-Studio-Declined` | Owner · Private · Content studio · Declined | state | [R9-Studio-Declined.jpg](../screenshots/part1/R9-Studio-Declined.jpg) |
| `R9-Studio-Empty` | Owner · Private · Content studio · No ideas yet | step | [R9-Studio-Empty.jpg](../screenshots/part1/R9-Studio-Empty.jpg) |
| `R9-Studio-Failed` | Owner · Private · Content studio · Post failed | state | [R9-Studio-Failed.jpg](../screenshots/part1/R9-Studio-Failed.jpg) |

## Owner · Private · Final check of a video, channels and results

**Flow**

```
/private/channels → Give an idea → dialog → sent to Walter → Read the script → /private/video/:id/direction → Make it → being made → final check
(Save the direction → Walter rewrites) (Not this one) (no video tool → Connect one) (stopped at its limit → allow more, or finish without the scene)
/private/video/:id → play → Publish this video → approved, planned
(Ask for changes → dialog → still being made → Add direction → final check again) (Plan the date → dialog) (/private/channels → Check the video) (nothing published yet) (/private/results → More like this → studio) (too early to tell)
```

**Handoff notes**

- Routes: /private/video/:id, /private/channels, /private/results
- Data: video → {title, text, channel, length, state:making|ready|approved, frames[], url}. channels → [{name, next, step 0..3, paused}], published[]. results → [{title, where, date, seen, comments, followers}], next[]
- Actions: POST /private/video/:id/approve. POST /private/video/:id/changes {text}. Publishing needs a yes every time.
- States: Final check, Ask for changes (Dialog), Still being made, Approved, Channels, Nothing published yet, Plan the date (Dialog), Results, More like this (Toast), Too early to tell.
- Your ideas: POST /private/ideas {channel, about, direction?, start?}. about is required, checked on send. ideas → [{id, channel, about, state:sent|script|making|ready, at}].
- Direction: GET /private/video/:id/direction → {direction, length, voice, madeWith, frames[], estimate{scenes, stills, sound, script, total}, limit}. PUT saves and sends the script back to Walter. POST /private/video/:id/make is the yes that spends money. It is asked for every video and never becomes a rule.
- Cost: every video carries cost{scenes, stills, sound, script, total} and limit. At the limit the maker stops and asks (POST /private/video/:id/limit {allow}). Nothing is spent while the question waits.
- Private costs never reach /finances, Overview or the morning call.
- System Additions: VideoPlayer, PostResults table, Video cost line, Idea and direction.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-Video` | Owner · Private · Final check of a video · Default | step | [R9-Video.jpg](../screenshots/part1/R9-Video.jpg) |
| `R9-Video-Changes` | Owner · Private · Final check of a video · Ask for changes | state | [R9-Video-Changes.jpg](../screenshots/part1/R9-Video-Changes.jpg) |
| `R9-Video-Making` | Owner · Private · Final check of a video · Still being made | step | [R9-Video-Making.jpg](../screenshots/part1/R9-Video-Making.jpg) |
| `R9-Video-Approved` | Owner · Private · Final check of a video · Approved | state | [R9-Video-Approved.jpg](../screenshots/part1/R9-Video-Approved.jpg) |
| `R9-Channels` | Owner · Private · YouTube channels · Default | step | [R9-Channels.jpg](../screenshots/part1/R9-Channels.jpg) |
| `R9-Channels-Paused` | Owner · Private · YouTube channels · One channel paused | state | [R9-Channels-Paused.jpg](../screenshots/part1/R9-Channels-Paused.jpg) |
| `R9-Channels-Empty` | Owner · Private · YouTube channels · Nothing published yet | state | [R9-Channels-Empty.jpg](../screenshots/part1/R9-Channels-Empty.jpg) |
| `R9-Video-Limit` | Owner · Private · Final check of a video · Change the limit of this video | state | [R9-Video-Limit.jpg](../screenshots/part1/R9-Video-Limit.jpg) |
| `R9-Video-Limit-Saved` | Owner · Private · Final check of a video · Limit changed | state | [R9-Video-Limit-Saved.jpg](../screenshots/part1/R9-Video-Limit-Saved.jpg) |
| `R9-Video-Direct` | Owner · Private · Final check of a video · Add direction while it is made | state | [R9-Video-Direct.jpg](../screenshots/part1/R9-Video-Direct.jpg) |
| `R9-Video-OverLimit` | Owner · Private · Final check of a video · Stopped at its limit | state | [R9-Video-OverLimit.jpg](../screenshots/part1/R9-Video-OverLimit.jpg) |
| `R9-Channels-Date` | Owner · Private · YouTube channels · Plan the date | step | [R9-Channels-Date.jpg](../screenshots/part1/R9-Channels-Date.jpg) |
| `R9-Channels-Idea` | Owner · Private · YouTube channels · Your idea for a video | step | [R9-Channels-Idea.jpg](../screenshots/part1/R9-Channels-Idea.jpg) |
| `R9-Channels-Idea-Missing` | Owner · Private · YouTube channels · Your idea, nothing typed | state | [R9-Channels-Idea-Missing.jpg](../screenshots/part1/R9-Channels-Idea-Missing.jpg) |
| `R9-Channels-Idea-Sent` | Owner · Private · YouTube channels · Your idea is with Walter | state | [R9-Channels-Idea-Sent.jpg](../screenshots/part1/R9-Channels-Idea-Sent.jpg) |
| `R9-Video-Direction` | Owner · Private · Script and direction · Default | step | [R9-Video-Direction.jpg](../screenshots/part1/R9-Video-Direction.jpg) |
| `R9-Video-Direction-Changed` | Owner · Private · Script and direction · Direction saved | state | [R9-Video-Direction-Changed.jpg](../screenshots/part1/R9-Video-Direction-Changed.jpg) |
| `R9-Video-Direction-NoTool` | Owner · Private · Script and direction · No video tool connected | state | [R9-Video-Direction-NoTool.jpg](../screenshots/part1/R9-Video-Direction-NoTool.jpg) |
| `R9-Video-Direction-Started` | Owner · Private · Script and direction · Being made | step | [R9-Video-Direction-Started.jpg](../screenshots/part1/R9-Video-Direction-Started.jpg) |
| `R9-Video-Direction-Dropped` | Owner · Private · Script and direction · Not made | state | [R9-Video-Direction-Dropped.jpg](../screenshots/part1/R9-Video-Direction-Dropped.jpg) |
| `R9-Results` | Owner · Private · Results of posts · Default | step | [R9-Results.jpg](../screenshots/part1/R9-Results.jpg) |
| `R9-Results-More` | Owner · Private · Results of posts · More like this | state | [R9-Results-More.jpg](../screenshots/part1/R9-Results-More.jpg) |
| `R9-Results-Early` | Owner · Private · Results of posts · Too early to tell | state | [R9-Results-Early.jpg](../screenshots/part1/R9-Results-Early.jpg) |

## Owner · Private · Your team and private settings

**Flow**

```
/private/team → ask, or call
(/private/settings → Connect, Sign in again, Manage) (sign-in expired → Sign in again)
```

**Handoff notes**

- Routes: /private/team, /private/settings
- Data: team → [{name, role, face, task, state}]. settings → {connections[5], videoTools[{name, state, usedBy, monthSpent}], videoBudget{perVideo, perMonth, spent}, sources[], briefTimes[3], postTimes, interests[]}
- Video tools: Higgsfield connects with a key ID and a secret (POST /private/video-tools {service, keyId, secret}). Both are write-only: stored encrypted, never returned by any endpoint. One Higgsfield key opens Seedance 2.5, so ByteDance directly is a second choice, not a need. The balance is prepaid at the service in US dollars and topped up there by the owner.
- Video budget: PUT /private/settings/video-budget {perVideo, perMonth}. Both are set by the owner and stand alone: no business budget feeds them or draws on them. perVideo is only the limit a new video starts with. Each video carries its own limit, changeable at any time (PUT /private/video/:id/limit {limit}, never below what is spent). At the month limit nothing more is made until it is raised or the month ends.
- States: Team working, Team waiting for you, Settings (Medium not connected), Sign-in expired, No video tool, Connect a video tool (Dialog), Key refused, Connected, Manage (Dialog), Remove (Dialog).
- The reply helper, the weekly review and the helper for personal admin are shown as suggestions only. You have not agreed to them.
- System Additions: private settings rows (source Switch, time Field).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R9-Team` | Owner · Private · Your team · Working | step | [R9-Team.jpg](../screenshots/part1/R9-Team.jpg) |
| `R9-Team-Waiting` | Owner · Private · Your team · Waiting for you | state | [R9-Team-Waiting.jpg](../screenshots/part1/R9-Team-Waiting.jpg) |
| `R9-Settings` | Owner · Private · Private settings · Default, one not connected | step | [R9-Settings.jpg](../screenshots/part1/R9-Settings.jpg) |
| `R9-Settings-Expired` | Owner · Private · Private settings · Sign-in expired | state | [R9-Settings-Expired.jpg](../screenshots/part1/R9-Settings-Expired.jpg) |
| `R9-Settings-Connect` | Owner · Private · Private settings · Connect or sign in again | step | [R9-Settings-Connect.jpg](../screenshots/part1/R9-Settings-Connect.jpg) |
| `R9-Settings-Video-None` | Owner · Private · Private settings · No video tool connected | step | [R9-Settings-Video-None.jpg](../screenshots/part1/R9-Settings-Video-None.jpg) |
| `R9-Settings-Video` | Owner · Private · Private settings · Connect a video tool | state | [R9-Settings-Video.jpg](../screenshots/part1/R9-Settings-Video.jpg) |
| `R9-Settings-Video-Error` | Owner · Private · Private settings · The key is refused | state | [R9-Settings-Video-Error.jpg](../screenshots/part1/R9-Settings-Video-Error.jpg) |
| `R9-Settings-Video-Connected` | Owner · Private · Private settings · Video tool connected | step | [R9-Settings-Video-Connected.jpg](../screenshots/part1/R9-Settings-Video-Connected.jpg) |
| `R9-Settings-Video-Budget` | Owner · Private · Private settings · Video limits saved | step | [R9-Settings-Video-Budget.jpg](../screenshots/part1/R9-Settings-Video-Budget.jpg) |
| `R9-Settings-Video-MonthLimit` | Owner · Private · Private settings · The month's video budget is used | state | [R9-Settings-Video-MonthLimit.jpg](../screenshots/part1/R9-Settings-Video-MonthLimit.jpg) |
| `R9-Settings-Video-Manage` | Owner · Private · Private settings · Manage the video tool | state | [R9-Settings-Video-Manage.jpg](../screenshots/part1/R9-Settings-Video-Manage.jpg) |
| `R9-Settings-Video-Remove` | Owner · Private · Private settings · Remove the video tool, confirm | state | [R9-Settings-Video-Remove.jpg](../screenshots/part1/R9-Settings-Video-Remove.jpg) |
| `R9-Settings-Source` | Owner · Private · Private settings · Add a source | state | [R9-Settings-Source.jpg](../screenshots/part1/R9-Settings-Source.jpg) |
| `R9-Settings-Interests` | Owner · Private · Private settings · Change interests | state | [R9-Settings-Interests.jpg](../screenshots/part1/R9-Settings-Interests.jpg) |
