# 5 Growth and sales

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Growth · This week, three layouts to choose from

**Flow**

```
Three layouts of the same screen. Pick one, the others can be deleted.
A Today first (used on the rest of this page) · B Funnel first · C One card per channel
```

**UX suggestion**

The brief asks for three layouts and a choice. Because you asked not to be stopped, all three are drawn and the rest of this page uses A.
A puts the three things only you can do first, then the goal and the single test, then the comparison. It teaches in the side column. Best when you open Growth every morning.
B leads with the five steps from stranger to customer and names the weak step. Best when you want to see where buyers drop out.
C gives each channel a card with six months of bars. Best once there are more than five channels.
Trade-off: A shows the funnel small. B pushes today's actions below the fold. C needs the most reading.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Growth-A` | Owner · Growth · This week · Layout A, today first | step | [R5-Growth-A.jpg](../screenshots/part1/R5-Growth-A.jpg) |
| `R5-Growth-B` | Owner · Growth · This week · Layout B, funnel first | step | [R5-Growth-B.jpg](../screenshots/part1/R5-Growth-B.jpg) |
| `R5-Growth-C` | Owner · Growth · This week · Layout C, one card per channel | step | [R5-Growth-C.jpg](../screenshots/part1/R5-Growth-C.jpg) |

## Owner · Growth · This week

**Flow**

```
/business/:id?tab=growth → Today list → messages, content, or the test
(Pick the test → dialog → running) (Stop it → confirm → stopped, with Undo) (before the first customer) (no channel works yet → Pause the paid channels)
```

**Handoff notes**

- Route: /business/:id/growth
- Data: GET /businesses/:id/growth → {today[]:{id, title, note, turn}, goal:{text, now, target}, test:{title, change, measure, cost, soFar}|null, channels[]:{name, spent, customers, costPer, verdict}, funnel[5], learn[]}
- Actions: POST /growth/test {id}. POST /channels/:id/stop. Starting or raising a paid channel is money: it becomes a Question.
- Rule: Growth OS does not rebuild the ad manager or the email sender. It shows status, drafts and approvals and links out.
- Teaching: the Accordion answers are written per business from its own numbers.
- States: Default, Test not picked, Pick the test (Dialog), Stop a channel (Dialog), Stopped (Toast), Before the first customer, No channel works yet.
- A11y: the channel table is a real table. Verdict is a word with an icon.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Growth` | Owner · Growth · This week · Default | step | [R5-Growth.jpg](../screenshots/part1/R5-Growth.jpg) |
| `R5-Growth-NoTest` | Owner · Growth · This week · Test not picked | state | [R5-Growth-NoTest.jpg](../screenshots/part1/R5-Growth-NoTest.jpg) |
| `R5-Growth-Test` | Owner · Growth · This week · Pick the weekly test | step | [R5-Growth-Test.jpg](../screenshots/part1/R5-Growth-Test.jpg) |
| `R5-Growth-Stop` | Owner · Growth · This week · Stop a channel | step | [R5-Growth-Stop.jpg](../screenshots/part1/R5-Growth-Stop.jpg) |
| `R5-Growth-Stopped` | Owner · Growth · This week · Channel stopped | state | [R5-Growth-Stopped.jpg](../screenshots/part1/R5-Growth-Stopped.jpg) |
| `R5-Growth-Before` | Owner · Growth · This week · Before the first customer | step | [R5-Growth-Before.jpg](../screenshots/part1/R5-Growth-Before.jpg) |
| `R5-Growth-None` | Owner · Growth · This week · No channel works yet | state | [R5-Growth-None.jpg](../screenshots/part1/R5-Growth-None.jpg) |

## Owner · Growth · Contacts

**Flow**

```
/business/:id/growth/contacts → a person → history and the one next step → Mark a talk as held → saved
(Do not contact → confirm → removed, kept so they are never added again) (empty) (next step is a message → messages to send)
```

**Handoff notes**

- Route: /business/:id/growth/contacts?stage=
- Data: GET /contacts → [{id, who, firm, stage:new|written|replied|talk|trial|customer|doNotContact, lastTouch, next:{text, by, when}|null}]
- Rule: exactly one next step per person. A person marked do not contact has none, and is blocked in every business.
- Rule: no real customer names or faces in the design. Examples name a role and a place.
- Actions: POST /contacts/:id/talk. POST /contacts/:id/do-not-contact (danger, confirm).
- States: Default, A person (Dialog), Talk marked (Toast), Do not contact (Dialog), Removed person in the list, Empty.
- System Additions: ContactRow (who, stage Tag, last touch, one next step).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Contacts` | Owner · Growth · Contacts · Default | step | [R5-Contacts.jpg](../screenshots/part1/R5-Contacts.jpg) |
| `R5-Contacts-Empty` | Owner · Growth · Contacts · Empty | state | [R5-Contacts-Empty.jpg](../screenshots/part1/R5-Contacts-Empty.jpg) |
| `R5-Contacts-Add` | Owner · Growth · Contacts · Add a person | state | [R5-Contacts-Add.jpg](../screenshots/part1/R5-Contacts-Add.jpg) |
| `R5-Contact` | Owner · Growth · Contacts · One person | step | [R5-Contact.jpg](../screenshots/part1/R5-Contact.jpg) |
| `R5-Contact-Talk` | Owner · Growth · Contacts · Talk marked | state | [R5-Contact-Talk.jpg](../screenshots/part1/R5-Contact-Talk.jpg) |
| `R5-Contact-DNC` | Owner · Growth · Contacts · Do not contact, confirm | step | [R5-Contact-DNC.jpg](../screenshots/part1/R5-Contact-DNC.jpg) |
| `R5-Contacts-Removed` | Owner · Growth · Contacts · A person who asked to be removed | state | [R5-Contacts-Removed.jpg](../screenshots/part1/R5-Contacts-Removed.jpg) |

## Owner · Growth · Messages to send

**Flow**

```
/business/:id/growth/messages → read why this person and why now → Send this one → sent, with Undo for 30 seconds → next draft
(Edit → Save and send) (Skip → skipped) (bounced → new draft) (reply received → drafted answer) (daily limit reached → tomorrow 09:00)
```

**Handoff notes**

- Route: /business/:id/growth/messages
- Data: GET /messages/drafts → [{id, to, stage, whyPerson, whyNow, text, from}]. GET /messages/today → {sent, limit 20, replies}
- Action: POST /messages/:id/send, one at a time, only from a tap. There is no "send all". Undo holds the message for 30 seconds.
- The email goes out through the connected mail tool. Growth OS shows status, bounces and replies.
- States: Default, Editing, Sent, Skipped (Toast), Bounced, Reply received, Daily limit reached (send disabled, reason said beside it).
- A11y: the draft is a labelled textarea. The pink button is disabled with the reason in text when the limit is reached.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Messages` | Owner · Growth · Messages to send · Default | step | [R5-Messages.jpg](../screenshots/part1/R5-Messages.jpg) |
| `R5-Messages-Edit` | Owner · Growth · Messages to send · Editing | state | [R5-Messages-Edit.jpg](../screenshots/part1/R5-Messages-Edit.jpg) |
| `R5-Messages-Sent` | Owner · Growth · Messages to send · Sent | step | [R5-Messages-Sent.jpg](../screenshots/part1/R5-Messages-Sent.jpg) |
| `R5-Messages-Skipped` | Owner · Growth · Messages to send · Skipped | state | [R5-Messages-Skipped.jpg](../screenshots/part1/R5-Messages-Skipped.jpg) |
| `R5-Messages-Empty` | Owner · Growth · Messages to send · Empty | state | [R5-Messages-Empty.jpg](../screenshots/part1/R5-Messages-Empty.jpg) |
| `R5-Messages-Loading` | Owner · Growth · Messages to send · Loading | state | [R5-Messages-Loading.jpg](../screenshots/part1/R5-Messages-Loading.jpg) |
| `R5-Messages-Reply` | Owner · Growth · Messages to send · Reply received | step | [R5-Messages-Reply.jpg](../screenshots/part1/R5-Messages-Reply.jpg) |
| `R5-Messages-Bounced` | Owner · Growth · Messages to send · Bounced | state | [R5-Messages-Bounced.jpg](../screenshots/part1/R5-Messages-Bounced.jpg) |
| `R5-Messages-Limit` | Owner · Growth · Messages to send · Daily limit reached | state | [R5-Messages-Limit.jpg](../screenshots/part1/R5-Messages-Limit.jpg) |

## Owner · Growth · Content and creators

**Flow**

```
/business/:id/growth/content → Approve → approved, with Undo, planned
(Ask for changes → dialog → sent to Clara) (Plan the date → dialog) (creator → drafted offer → Send the offer) (post failed → Sign in again) (nothing waiting)
```

**Handoff notes**

- Route: /business/:id/growth/content
- Data: GET /content?state=waiting → [{id, kind:post|shortVideo|article|ad, where, title, text, plannedAt}]. GET /creators → [{who, audience, price, brought}]. GET /content/results → [{title, trials}]
- Action: POST /content/:id/approve publishes at plannedAt through the connected tool. Approval is per piece and never becomes a rule here.
- A failed post says what happened and what to do, and never posts twice.
- States: Default, Approved, Ask for changes (Dialog), Plan the date (Dialog), Offer to a creator (Dialog), Nothing waiting, Post failed.
- A11y: LinkedIn, X and YouTube icons only say where something goes, always with the word beside them.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Content` | Owner · Growth · Content and creators · Default | step | [R5-Content.jpg](../screenshots/part1/R5-Content.jpg) |
| `R5-Content-None` | Owner · Growth · Content and creators · Nothing waiting | state | [R5-Content-None.jpg](../screenshots/part1/R5-Content-None.jpg) |
| `R5-Content-Failed` | Owner · Growth · Content and creators · Post failed | state | [R5-Content-Failed.jpg](../screenshots/part1/R5-Content-Failed.jpg) |
| `R5-Content-Approved` | Owner · Growth · Content and creators · Approved | step | [R5-Content-Approved.jpg](../screenshots/part1/R5-Content-Approved.jpg) |
| `R5-Content-Changes` | Owner · Growth · Content and creators · Ask for changes | state | [R5-Content-Changes.jpg](../screenshots/part1/R5-Content-Changes.jpg) |
| `R5-Content-Date` | Owner · Growth · Content and creators · Plan the date | step | [R5-Content-Date.jpg](../screenshots/part1/R5-Content-Date.jpg) |
| `R5-Content-Offer` | Owner · Growth · Content and creators · Offer to a creator | state | [R5-Content-Offer.jpg](../screenshots/part1/R5-Content-Offer.jpg) |

## Owner · Growth · The plan to win customers

**Flow**

```
/business/:id/growth/plan → six answers → Change an answer → saved, drafts follow
(the leak → this week's test) (Add a proof → the evidence list) (before the first customer → every answer is a marked guess)
```

**Handoff notes**

- Route: /business/:id/growth/plan
- Data: plan → {reader, readerBefore, ask, beliefs, stage, obstacle: value|trust|effort|price|noPrompt, evidence[]:{text, source, use: any|attributed|notYet, consent?}, promise, ignore[]}. funnel → [{step, people, rate, note}], leak → {step, why, testId}.
- Every agent that writes for buyers reads this plan first. A draft carries planVersion. When an answer changes, drafts written for the old one are marked and re-drafted, not sent.
- Evidence caps claims: POST /drafts/:id/check compares each claim with evidence[]. A claim with no proof is removed or the draft waits for the owner. Quotes need consent and show role and town only.
- Before the first customer every answer has guess:true and is shown as a guess wherever it is used.
- States: Default, Change an answer (Dialog), Changed (Banner with Undo), Add a proof (Dialog), Before the first customer.
- System Additions: Fact card (2), Data table (3).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Plan` | Owner · Growth · The plan · Default | step | [R5-Plan.jpg](../screenshots/part1/R5-Plan.jpg) |
| `R5-Plan-Edit` | Owner · Growth · The plan · Change an answer | state | [R5-Plan-Edit.jpg](../screenshots/part1/R5-Plan-Edit.jpg) |
| `R5-Plan-Saved` | Owner · Growth · The plan · Changed | state | [R5-Plan-Saved.jpg](../screenshots/part1/R5-Plan-Saved.jpg) |
| `R5-Plan-Proof` | Owner · Growth · The plan · Add a proof | step | [R5-Plan-Proof.jpg](../screenshots/part1/R5-Plan-Proof.jpg) |
| `R5-Plan-Before` | Owner · Growth · The plan · Before the first customer | state | [R5-Plan-Before.jpg](../screenshots/part1/R5-Plan-Before.jpg) |

## Owner · Growth · Channels

**Flow**

```
/business/:id/growth/channels → one channel → what it brought, what it taught → stop or change
(Start a channel → dialog → started, with Undo) (not started → the growth lab's view) (the tools behind them → growth tools)
```

**Handoff notes**

- Route: /business/:id/growth/channels, /business/:id/growth/channels/:id
- Data: channels → [{id, name, group: paid|outreach|social|earned, state: running|testing|stopped|notStarted, since, spent, reached, customers, costPerCustomer, verdict: Keep|Watch|Drop, runBy, tool}]. One channel adds weekly[], budget, lessons{wins[], misses[]}.
- Verdict rule: Watch until four weeks or 20 talks. Then Keep if one customer costs less than the payback line of the plan, else Drop. The owner stops a channel, an agent never does.
- Customers are counted by first touch (where the buyer first met us), from the sign-up source and the contact history.
- Start a channel: POST /channels {kind, runBy, cadence}. It costs no money by itself. Paid channels open a budget request instead.
- States: Default, One channel, Start a channel (Dialog), Started (Banner with Undo).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Channels` | Owner · Growth · Channels · Default | step | [R5-Channels.jpg](../screenshots/part1/R5-Channels.jpg) |
| `R5-Channels-Start` | Owner · Growth · Channels · Start a channel | state | [R5-Channels-Start.jpg](../screenshots/part1/R5-Channels-Start.jpg) |
| `R5-Channels-Started` | Owner · Growth · Channels · Channel started | state | [R5-Channels-Started.jpg](../screenshots/part1/R5-Channels-Started.jpg) |
| `R5-Channel` | Owner · Growth · Channels · One channel | step | [R5-Channel.jpg](../screenshots/part1/R5-Channel.jpg) |

## Owner · Growth · Social posts on every network

**Flow**

```
/business/:id/growth/social → a draft → one idea in five forms → yes for one network → planned, with Undo
(Not this one → dropped) (How they did → pay for one post → dialog → paid) (Replies → Send reply, or Open X to reply) (no network connected → growth tools) (a post failed → Sign in again)
```

**Handoff notes**

- Routes: /business/:id/growth/social, /social/:ideaId, /social/results, /social/replies
- Data: ideas → [{id, title, signalId?, planObstacle, formats[]:{network: linkedin|x|facebook|instagram|tiktok, text|frames[], when, kind: organic|paid, budget?, state: draft|waiting|approved|out|failed, draftedWith: muse|grok}]. results → [{post, network, kind, seen, visits, trials, customers, cost}], sorted by customers then trials. replies → [{network, who{role, place}, said, suggestion, by}].
- Each network needs its own yes (POST /social/:formatId/approve). A paid post needs the yes for the money as well (POST /social/:formatId/boost {limit}), taken from the marketing budget.
- Tools: Muse (Meta) drafts and reads Facebook and Instagram numbers. Grok drafts X posts and reply suggestions and reads X. Posting goes through each network's own connection, after the yes. Replies on X open X with the text ready (X does not allow programmatic replies on self-serve access, checked 26 December 2026). On other networks the reply is sent on the yes.
- Every draft and reply passes the claims check against the plan's evidence list before it can be approved.
- Customers per post come from the tagged link on the post and the sign-up source.
- States: Default, Approved (Banner with Undo), Dropped, One idea in five forms, How they did, Too early, Pay for one post (Dialog), Paid, Replies, Reply sent, No replies, No network connected, A post failed.
- System Additions: Draft card (24), Network icons (25).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Social` | Owner · Growth · Social · Posts waiting and the week | step | [R5-Social.jpg](../screenshots/part1/R5-Social.jpg) |
| `R5-Social-Approved` | Owner · Growth · Social · One post approved | state | [R5-Social-Approved.jpg](../screenshots/part1/R5-Social-Approved.jpg) |
| `R5-Social-Dropped` | Owner · Growth · Social · One post dropped | state | [R5-Social-Dropped.jpg](../screenshots/part1/R5-Social-Dropped.jpg) |
| `R5-Social-Failed` | Owner · Growth · Social · A post failed | state | [R5-Social-Failed.jpg](../screenshots/part1/R5-Social-Failed.jpg) |
| `R5-Social-None` | Owner · Growth · Social · No network connected | state | [R5-Social-None.jpg](../screenshots/part1/R5-Social-None.jpg) |
| `R5-Social-One` | Owner · Growth · Social · One idea, the LinkedIn form | step | [R5-Social-One.jpg](../screenshots/part1/R5-Social-One.jpg) |
| `R5-Social-One-X` | Owner · Growth · Social · One idea, the X form | state | [R5-Social-One-X.jpg](../screenshots/part1/R5-Social-One-X.jpg) |
| `R5-Social-One-Facebook` | Owner · Growth · Social · One idea, the Facebook form | state | [R5-Social-One-Facebook.jpg](../screenshots/part1/R5-Social-One-Facebook.jpg) |
| `R5-Social-One-Instagram` | Owner · Growth · Social · One idea, the Instagram form | state | [R5-Social-One-Instagram.jpg](../screenshots/part1/R5-Social-One-Instagram.jpg) |
| `R5-Social-One-TikTok` | Owner · Growth · Social · One idea, the TikTok form | state | [R5-Social-One-TikTok.jpg](../screenshots/part1/R5-Social-One-TikTok.jpg) |
| `R5-Social-Results` | Owner · Growth · Social · How each post did | step | [R5-Social-Results.jpg](../screenshots/part1/R5-Social-Results.jpg) |
| `R5-Social-Results-Early` | Owner · Growth · Social · Too early to tell | state | [R5-Social-Results-Early.jpg](../screenshots/part1/R5-Social-Results-Early.jpg) |
| `R5-Social-Boost` | Owner · Growth · Social · Pay for one post | state | [R5-Social-Boost.jpg](../screenshots/part1/R5-Social-Boost.jpg) |
| `R5-Social-Boosted` | Owner · Growth · Social · One post is paid for | state | [R5-Social-Boosted.jpg](../screenshots/part1/R5-Social-Boosted.jpg) |
| `R5-Social-Replies` | Owner · Growth · Social · Replies to give | step | [R5-Social-Replies.jpg](../screenshots/part1/R5-Social-Replies.jpg) |
| `R5-Social-Replies-Sent` | Owner · Growth · Social · Reply sent | state | [R5-Social-Replies-Sent.jpg](../screenshots/part1/R5-Social-Replies-Sent.jpg) |
| `R5-Social-Replies-Empty` | Owner · Growth · Social · Nobody is waiting | state | [R5-Social-Replies-Empty.jpg](../screenshots/part1/R5-Social-Replies-Empty.jpg) |

## Owner · Growth · Paid ads

**Flow**

```
/business/:id/growth/ads → Clara suggests a campaign → Read the ads first → the two ads and the words → Start it → running
(Stop a campaign → stopped, with Undo) (budget used → ads paused → the question in the inbox) (no ad account → Connect) (Connect an ad account → sign in on its own page)
```

**Handoff notes**

- Routes: /business/:id/growth/ads, /ads/campaigns/new/:proposalId
- Data: campaigns → [{id, name, account: google|meta|linkedin|x|tiktok|chatgpt, dailyBudget|total, spent, clicks, trials, customers, costPerCustomer, state}]. words → [{text, spent, customers, verdict}]. proposals → [{id, why, dailyBudget, days, cap, ads[]:{headline, text}, words[], negative[], where, when}].
- Money: a new campaign, a new network and any spend above the marketing budget are a Question (owner's yes). Inside an approved campaign the Ads manager changes words, texts and times alone.
- Ad accounts connect by sign-in on the network's own page (Google Ads, Meta, LinkedIn, X, TikTok, and OpenAI's Ads Manager for ads in ChatGPT, self-serve in Europe since 31 August 2026). The owner signs up there, never an agent. The limit starts at €0 and rises only with an approved campaign.
- Every ad text passes the claims check. Customers come from the click id on the sign-up and from Stripe.
- States: Default (a proposal waits), One proposal, Started, Stopped, Budget used (ads paused), No ad account, Connect (Dialog).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Ads` | Owner · Growth · Paid ads · Default | step | [R5-Ads.jpg](../screenshots/part1/R5-Ads.jpg) |
| `R5-Ads-Stopped` | Owner · Growth · Paid ads · A campaign stopped | state | [R5-Ads-Stopped.jpg](../screenshots/part1/R5-Ads-Stopped.jpg) |
| `R5-Ads-Limit` | Owner · Growth · Paid ads · The budget is used | state | [R5-Ads-Limit.jpg](../screenshots/part1/R5-Ads-Limit.jpg) |
| `R5-Ads-None` | Owner · Growth · Paid ads · No ad account connected | state | [R5-Ads-None.jpg](../screenshots/part1/R5-Ads-None.jpg) |
| `R5-Ads-New` | Owner · Growth · Paid ads · A new campaign to read | step | [R5-Ads-New.jpg](../screenshots/part1/R5-Ads-New.jpg) |
| `R5-Ads-Started` | Owner · Growth · Paid ads · Campaign started | state | [R5-Ads-Started.jpg](../screenshots/part1/R5-Ads-Started.jpg) |
| `R5-Ads-ChatGPT` | Owner · Growth · Paid ads · A test of ads in ChatGPT | step | [R5-Ads-ChatGPT.jpg](../screenshots/part1/R5-Ads-ChatGPT.jpg) |
| `R5-Ads-ChatGPT-Started` | Owner · Growth · Paid ads · ChatGPT test started | state | [R5-Ads-ChatGPT-Started.jpg](../screenshots/part1/R5-Ads-ChatGPT-Started.jpg) |
| `R5-Ads-Connect` | Owner · Growth · Paid ads · Connect an ad account | state | [R5-Ads-Connect.jpg](../screenshots/part1/R5-Ads-Connect.jpg) |

## Owner · Growth · Cold outreach

**Flow**

```
/business/:id/growth/outreach → a new list waits → Read the emails first → three emails and the list → Start it → running
(replies → Messages to send) (too many came back → sending paused → the list) (no sending tool → Connect Instantly → key → connected, warming up)
```

**Handoff notes**

- Routes: /business/:id/growth/outreach, /outreach/sequences/:id
- Data: health → {inboxPlacement, bounceRate, spamComplaints, sentToday, dailyLimit, mailboxes[]}. lists → [{id, who, size, sent, opened, replied, talks, customers, state}]. sequence → {steps[]:{day, onlyIfNoReply, subject, text}, list{source, checked, leftOut}, perDay}.
- Tool: Instantly, API v2, by a scoped key (campaigns, leads, accounts, replies). The key is write-only. Warm-up, sending and inbox tests run there. Replies arrive by webhook into Messages to send, where each answer is the owner's to send.
- The yes: one yes starts one sequence to one list (POST /outreach/sequences/:id/start). Changing a text after the start needs a new yes. A reply or "stop" ends the sequence for that person.
- Guard rules, enforced on every send and not switchable: work addresses only, sender and a way to stop in every email, stop means never again in any business, at most 3 emails a person, then six months of rest. Sending pauses by itself at 3% bounced, at under 85% inbox placement, or on one spam complaint.
- A new country starts only after its rule on cold email is checked and noted in Memory.
- States: Default (a list waits), Read the emails, Started, Sending paused, No sending tool, Connect (Dialog), The key is refused, Connected and warming up.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Outreach` | Owner · Growth · Outreach · Default | step | [R5-Outreach.jpg](../screenshots/part1/R5-Outreach.jpg) |
| `R5-Outreach-Started` | Owner · Growth · Outreach · Sequence started | state | [R5-Outreach-Started.jpg](../screenshots/part1/R5-Outreach-Started.jpg) |
| `R5-Outreach-Paused` | Owner · Growth · Outreach · Sending paused | state | [R5-Outreach-Paused.jpg](../screenshots/part1/R5-Outreach-Paused.jpg) |
| `R5-Outreach-Sequence` | Owner · Growth · Outreach · Read the emails first | step | [R5-Outreach-Sequence.jpg](../screenshots/part1/R5-Outreach-Sequence.jpg) |
| `R5-Outreach-NoTool` | Owner · Growth · Outreach · No sending tool | step | [R5-Outreach-NoTool.jpg](../screenshots/part1/R5-Outreach-NoTool.jpg) |
| `R5-Outreach-Connect` | Owner · Growth · Outreach · Connect Instantly | state | [R5-Outreach-Connect.jpg](../screenshots/part1/R5-Outreach-Connect.jpg) |
| `R5-Outreach-Connect-Error` | Owner · Growth · Outreach · The key is refused | state | [R5-Outreach-Connect-Error.jpg](../screenshots/part1/R5-Outreach-Connect-Error.jpg) |
| `R5-Outreach-Connected` | Owner · Growth · Outreach · Connected, warming up | state | [R5-Outreach-Connected.jpg](../screenshots/part1/R5-Outreach-Connected.jpg) |

## Owner · Growth · The YouTube channel of the business

**Flow**

```
/business/:id/growth/video → Check the video → play → Publish this video → planned, with Undo
(Ask for changes → dialog → back to the channel) (Give an idea → dialog) (no channel → Connect YouTube → sign in on its own page)
```

**Handoff notes**

- Routes: /business/:id/growth/video, /video/:id
- Data: channel → {name, connected, next{title, step 0..3, cost, limit}}, ideas[], published[]:{title, date, views, trials, customers, cost}.
- One YouTube channel per business, connected by sign-in on YouTube's own page, separate from the private channels on page 9. Private videos and business videos never share a channel, a budget or a report.
- Video tools (Higgsfield, with Seedance 2.5) are shared connections. The cost of a business video is counted in that business's marketing budget, with the same per-video limit pattern as on the private side.
- The link under every video is tagged, so trials and customers can be counted for it.
- States: Default (first video waits), Final check, Approved, Ask for changes (Dialog), Give an idea (Dialog), No channel yet, Connect (Dialog).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Video` | Owner · Growth · YouTube · The channel | step | [R5-Video.jpg](../screenshots/part1/R5-Video.jpg) |
| `R5-Video-Approved` | Owner · Growth · YouTube · Video approved | state | [R5-Video-Approved.jpg](../screenshots/part1/R5-Video-Approved.jpg) |
| `R5-Video-Idea` | Owner · Growth · YouTube · Give an idea | state | [R5-Video-Idea.jpg](../screenshots/part1/R5-Video-Idea.jpg) |
| `R5-Video-None` | Owner · Growth · YouTube · No channel yet | state | [R5-Video-None.jpg](../screenshots/part1/R5-Video-None.jpg) |
| `R5-Video-Connect` | Owner · Growth · YouTube · Connect a channel | state | [R5-Video-Connect.jpg](../screenshots/part1/R5-Video-Connect.jpg) |
| `R5-Video-Check` | Owner · Growth · YouTube · Final check of a video | step | [R5-Video-Check.jpg](../screenshots/part1/R5-Video-Check.jpg) |
| `R5-Video-Changes` | Owner · Growth · YouTube · Ask for changes | state | [R5-Video-Changes.jpg](../screenshots/part1/R5-Video-Changes.jpg) |

## Owner · Growth · Signals

**Flow**

```
/business/:id/growth/signals → one signal → what was seen, what it means → one of three things to do → replies, drafts or the lab
(filter by kind) (more unhappy people than usual → read them) (nothing is listening → connect a source)
```

**Handoff notes**

- Routes: /business/:id/growth/signals, /signals/:id
- Data: mood → {glad, curious, doubtful, annoyed, weekly[]}. signals → [{id, kind: buying|competitor|complaint|question|trend, title, seen{where[], people, when}, means, do[]:{horizon: today|week|month, title, to}, by, sure}].
- Sources: X through Grok, Facebook and Instagram through Muse, Google search data, reviews, support notes, public competitor pages. Public text only. People are shown by role and place, never by name or handle.
- The Listener groups posts by the person behind them, so one loud voice is one signal. Kind and fit with the plan's reader are typed decisions (decision model), shown with how sure.
- A signal never acts by itself. Each thing to do opens a draft, a reply, a task or a lab test, which then follows its own yes.
- A spike rule raises a Banner when unhappy posts pass three times the four-week average.
- States: Default, Filtered, One signal, More unhappy than usual, Nothing is listening.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Signals` | Owner · Growth · Signals · Default | step | [R5-Signals.jpg](../screenshots/part1/R5-Signals.jpg) |
| `R5-Signals-Buying` | Owner · Growth · Signals · Filtered to one kind | state | [R5-Signals-Buying.jpg](../screenshots/part1/R5-Signals-Buying.jpg) |
| `R5-Signals-Spike` | Owner · Growth · Signals · More unhappy people than usual | state | [R5-Signals-Spike.jpg](../screenshots/part1/R5-Signals-Spike.jpg) |
| `R5-Signals-None` | Owner · Growth · Signals · Nothing is listening | state | [R5-Signals-None.jpg](../screenshots/part1/R5-Signals-None.jpg) |
| `R5-Signal` | Owner · Growth · Signals · One signal | step | [R5-Signal.jpg](../screenshots/part1/R5-Signal.jpg) |

## Owner · Growth · The growth lab of this business

**Flow**

```
/business/:id/growth/lab → a suggestion → Try it → running, with Undo
(No → reason → declined, remembered) (every idea, scored) (the playbook → lessons and rules) (no new suggestion → Ask the lab)
```

**Handoff notes**

- Routes: /business/:id/growth/lab, /lab/playbook
- Data: suggestions → [{id, kind: opportunity|channel|offer|experiment|tool, title, problem, gives, cost, you, by, trial, state: null|try|save|no, reason?}]. backlog → [{idea, kind, impact 1..10, confidence 1..10, ease 1..10, score, state}]. playbook → {wins[], misses[]:{text, learned}, rules[]}.
- Each business has its own growth lab. It is led by the business manager, fed by the business's own agents, and borrows the Listener, the Data scout and the Platform scout from the shared teams. The company R&D lab on page 4 stays for tools, data and methods that serve every business.
- Inputs: the plan (the leak and the obstacle), signals, channel results, the playbook, and lessons from the other businesses through Memory.
- One test runs at a time, the highest score first. Try it starts a test with an end date and one number to read. A lab suggestion never spends money or publishes by itself: those steps keep their own yes.
- States: Default, Trying one, Declined with a reason, No new suggestion, The playbook.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Lab` | Owner · Growth · Growth lab · Default | step | [R5-Lab.jpg](../screenshots/part1/R5-Lab.jpg) |
| `R5-Lab-Tried` | Owner · Growth · Growth lab · Trying one | state | [R5-Lab-Tried.jpg](../screenshots/part1/R5-Lab-Tried.jpg) |
| `R5-Lab-Declined` | Owner · Growth · Growth lab · Declined, with a reason | state | [R5-Lab-Declined.jpg](../screenshots/part1/R5-Lab-Declined.jpg) |
| `R5-Lab-None` | Owner · Growth · Growth lab · No new suggestion | state | [R5-Lab-None.jpg](../screenshots/part1/R5-Lab-None.jpg) |
| `R5-Lab-Playbook` | Owner · Growth · Growth lab · The playbook | step | [R5-Lab-Playbook.jpg](../screenshots/part1/R5-Lab-Playbook.jpg) |

## Owner · Growth · Results

**Flow**

```
/business/:id/growth/results → where customers came from, what one costs, when it pays back, the week in words
(too early to tell → this week)
```

**Handoff notes**

- Route: /business/:id/growth/results
- Data: bySource → [{channel, customers, costEach}], economics → {costPerCustomer, monthly, paybackMonths, retained{of, n}}, costTrend[], bySourceRetention[], weekly → {wins[], misses[]:{text, learned}, by}.
- First touch decides the source. Payback = cost per customer divided by monthly price. Under 10 customers the page shows Too early and points to talks and trials instead.
- The weekly report is written by the business manager every Friday, and is the same text used in the morning call.
- States: Default, Too early to tell.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Results` | Owner · Growth · Results · Default | step | [R5-Results.jpg](../screenshots/part1/R5-Results.jpg) |
| `R5-Results-Early` | Owner · Growth · Results · Too early to tell | state | [R5-Results-Early.jpg](../screenshots/part1/R5-Results-Early.jpg) |

## Owner · Growth · Growth tools and connections

**Flow**

```
/business/:id/growth/tools → a connection → Manage (Costs and access)
(sign-in expired → Sign in again → on the network's own page → connected again) (Instantly → key) (an ad account → sign in) (a tool is missing → Suggest a service)
```

**Handoff notes**

- Route: /business/:id/growth/tools. A filtered view of /access for one business: same records, same rules.
- How each connects: Muse by sign-in on Meta's page (drafts, trends, Facebook and Instagram numbers). Grok by sign-in with the X account (drafts, reply suggestions, reading X). Networks and ad accounts by sign-in on their own pages. Instantly and Higgsfield by key, write-only. Stripe and Google search data are read only.
- No tool posts, pays or sends by itself. A tool acts only on an item that carries the owner's yes, and the Guard checks that on every call.
- Checked on 26 December 2026: Muse drafts and reads Meta numbers but needs a network connection to post elsewhere. Grok can draft and read X, and X does not allow programmatic replies on self-serve access, so replies open in X.
- States: Default (one sign-in expired), Sign in again (Dialog), Connected again.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Tools` | Owner · Growth · Growth tools · Default | step | [R5-Tools.jpg](../screenshots/part1/R5-Tools.jpg) |
| `R5-Tools-Connect` | Owner · Growth · Growth tools · Sign in again | state | [R5-Tools-Connect.jpg](../screenshots/part1/R5-Tools-Connect.jpg) |
| `R5-Tools-Fixed` | Owner · Growth · Growth tools · Connected again | state | [R5-Tools-Fixed.jpg](../screenshots/part1/R5-Tools-Fixed.jpg) |

## Owner · Growth · Communities, reviews and a launch

**Flow**

```
/business/:id/growth/community → a thread → read the answer → Post, or open the place with the answer ready → posted, in your name
(a moderator removed an answer → the lesson) (Reviews → invite every customer → reply to each review) (Launch → plan the day → getting ready) (one place → its communities and their rules) (Connect a place → you make the profile there → sign in) (nothing connected)
```

**Handoff notes**

- Routes: /business/:id/growth/community, /community/reddit, /community/reviews, /community/launch
- Data: places → [{id, kind: reddit|forum|trustpilot|producthunt|hackernews|indiehackers, profile, rule, month}]. threads → [{place, who{role, place}, said, answer, ruleCheck, postsBy: api|owner}]. reviews → [{score, who, text, date, reply?}], invitation{text, to: all, after}. launch → {date, name, tagline, firstComment, steps[]}.
- The owner makes every profile and account on the place's own page. Growth OS never signs up, and connects by sign-in to read public threads, the place's rules and replies to the owner's posts.
- Posting: an answer goes out under the owner's name, only on their tap. Where a place restricts posts made by tools (Reddit, Product Hunt), the place opens with the answer ready and the owner posts it there. postsBy says which.
- Rule check on every draft, from the place's own rules, re-read monthly: say who you are, name the product only where allowed, never the same answer twice, no votes asked for, no second account, no messages to members.
- Trustpilot: invitations go to every customer or to none, in neutral words, with no reward (its rule, checked 26 December 2026). Invitations and replies go through its business API after the yes. A review is quoted elsewhere only by role and town, and only with consent.
- Product Hunt: scheduled up to 30 days ahead, live for one day from 12:01 Pacific time, posted by the owner from a personal account. Asking for votes is against its rules (checked 26 December 2026).
- Threads that describe a problem this business could solve go to its growth lab. Problems no business solves go to the idea factory.
- States: Default, Posted, An answer was removed, Nothing connected, Connect (Dialog), Reddit, Reviews, Read the invitation (Dialog), Invited, Reply posted, No review yet, Launch, Launch planned.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Community` | Owner · Growth · Community · Threads worth answering | step | [R5-Community.jpg](../screenshots/part1/R5-Community.jpg) |
| `R5-Community-Answered` | Owner · Growth · Community · Answer posted | state | [R5-Community-Answered.jpg](../screenshots/part1/R5-Community-Answered.jpg) |
| `R5-Community-Removed` | Owner · Growth · Community · An answer was removed | state | [R5-Community-Removed.jpg](../screenshots/part1/R5-Community-Removed.jpg) |
| `R5-Community-None` | Owner · Growth · Community · Nothing connected | state | [R5-Community-None.jpg](../screenshots/part1/R5-Community-None.jpg) |
| `R5-Community-Connect` | Owner · Growth · Community · Connect a place | state | [R5-Community-Connect.jpg](../screenshots/part1/R5-Community-Connect.jpg) |
| `R5-Community-Reddit` | Owner · Growth · Community · Reddit and its rules | step | [R5-Community-Reddit.jpg](../screenshots/part1/R5-Community-Reddit.jpg) |
| `R5-Community-Reviews` | Owner · Growth · Community · Reviews | step | [R5-Community-Reviews.jpg](../screenshots/part1/R5-Community-Reviews.jpg) |
| `R5-Community-Reviews-Invite` | Owner · Growth · Community · Read the invitation | state | [R5-Community-Reviews-Invite.jpg](../screenshots/part1/R5-Community-Reviews-Invite.jpg) |
| `R5-Community-Reviews-Invited` | Owner · Growth · Community · Every customer invited | state | [R5-Community-Reviews-Invited.jpg](../screenshots/part1/R5-Community-Reviews-Invited.jpg) |
| `R5-Community-Reviews-Replied` | Owner · Growth · Community · Reply posted | state | [R5-Community-Reviews-Replied.jpg](../screenshots/part1/R5-Community-Reviews-Replied.jpg) |
| `R5-Community-Reviews-None` | Owner · Growth · Community · No review yet | state | [R5-Community-Reviews-None.jpg](../screenshots/part1/R5-Community-Reviews-None.jpg) |
| `R5-Community-Launch` | Owner · Growth · Community · A launch on Product Hunt | step | [R5-Community-Launch.jpg](../screenshots/part1/R5-Community-Launch.jpg) |
| `R5-Community-Launch-Planned` | Owner · Growth · Community · Launch planned | state | [R5-Community-Launch-Planned.jpg](../screenshots/part1/R5-Community-Launch-Planned.jpg) |

## Owner · Growth · Articles on your site, Medium and others

**Flow**

```
/business/:id/growth/articles → one article → Publish on my site → published, then the copies go out
(Medium opens with the article brought in → you publish there) (Ask for changes) (no article yet → the first idea)
```

**Handoff notes**

- Routes: /business/:id/growth/articles, /articles/:id
- Data: articles → [{id, title, state: idea|writing|waiting|published, text, signalId?, copies[]:{site: own|medium|linkedin|substack|devto|hashnode, when, state, postsBy: api|owner}]. results → [{article, site, reads, visits, trials, customers}].
- Order is fixed: the business's own site first, so it is the original. Every copy carries a link back (canonical) to it.
- Medium issues no new integration tokens (checked 26 December 2026). So Medium is opened on its import page with the article's address, and the owner publishes there. LinkedIn articles and Substack post through their own connections after the yes.
- One yes publishes on the own site and schedules the ticked copies. Each copy can be unticked before the yes. A short version for a community follows that community's rule check and is posted by the owner.
- Every article passes the claims check. Results come from tagged links and the sign-up source.
- States: Default, One article, Published, No article yet.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Articles` | Owner · Growth · Articles · Default | step | [R5-Articles.jpg](../screenshots/part1/R5-Articles.jpg) |
| `R5-Articles-None` | Owner · Growth · Articles · No article yet | state | [R5-Articles-None.jpg](../screenshots/part1/R5-Articles-None.jpg) |
| `R5-Article` | Owner · Growth · Articles · One article to read | step | [R5-Article.jpg](../screenshots/part1/R5-Article.jpg) |
| `R5-Article-Published` | Owner · Growth · Articles · Published | state | [R5-Article-Published.jpg](../screenshots/part1/R5-Article-Published.jpg) |

## Owner · Growth · Found in search and in AI answers

**Flow**

```
/business/:id/growth/found → what buyers type and where you stand → a page waits for your yes → Publish → published
(AI answers → the questions buyers ask and who is named → one question → what each tool said, where it read it → what to do) (search data not connected) (the first check is running)
```

**Handoff notes**

- Routes: /business/:id/growth/found, /found/ai, /found/ai/:questionId
- Search: queries → [{text, position, monthly, visits, trials, todo}] from Google search data. site → [{check, ok, note, taskId?}], run weekly: speed, crawlable, structured data, duplicate pages, links in.
- AI answers: questions[20] → {text, source: talks|forum|search, runs[]:{tool: chatgpt|gemini|perplexity|claude|aiOverview, named: bool, cited: bool, others[], sources[]}}. Each question is asked three times per tool, not signed in, from the business's country, on the same day each month. Named in one of three runs counts as named. The page says it is a sample.
- Nothing here is automatic publishing. A new or changed page is a draft with the claims check, and waits for the owner's yes like any content.
- Not done, by rule: pages written only for machines, hidden text, bought mentions or links. The Guard refuses a task that asks for them.
- Ads beside AI answers are a paid channel and live under Ads.
- What moves the number is kept in the playbook, with the month it was measured.
- States: Default (a page waits), Published, Search data not connected, AI answers, The first check is running, One question.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Found` | Owner · Growth · Search and AI · Found in search | step | [R5-Found.jpg](../screenshots/part1/R5-Found.jpg) |
| `R5-Found-Fixed` | Owner · Growth · Search and AI · Page published | state | [R5-Found-Fixed.jpg](../screenshots/part1/R5-Found-Fixed.jpg) |
| `R5-Found-None` | Owner · Growth · Search and AI · Search data not connected | state | [R5-Found-None.jpg](../screenshots/part1/R5-Found-None.jpg) |
| `R5-Found-AI` | Owner · Growth · Search and AI · Found in AI answers | step | [R5-Found-AI.jpg](../screenshots/part1/R5-Found-AI.jpg) |
| `R5-Found-AI-Early` | Owner · Growth · Search and AI · The first check is running | state | [R5-Found-AI-Early.jpg](../screenshots/part1/R5-Found-AI-Early.jpg) |
| `R5-Found-Question` | Owner · Growth · Search and AI · One question in four tools | step | [R5-Found-Question.jpg](../screenshots/part1/R5-Found-Question.jpg) |

## Owner · Growth · Product-market fit

**Flow**

```
/business/:id/growth/fit → not tested → Read the survey → Send → answers come in → the verdict, in one group → Aim at this group → plan changed, asked again in eight weeks
(All answers) (The talks → one talk → use a quote as proof) (Ask 2 more for a talk → asked) (Change the questions) (fit proven → budget suggestion) (no fit → compare and decide) (no customers yet → the check before launch) (loading)
```

**Handoff notes**

- Routes: /business/:id/growth/fit, /fit/survey, /fit/answers, /fit/talks, /fit/talks/:id
- Agents: the Fit researcher (Ines) sits in the idea factory team and runs the fit test for every launched business. A manager can hire a second one for a single business from the hiring form (role: Fit researcher). She writes and sends the survey, holds the talks and reads the answers. The Data scout reads retention, weekly use and word of mouth. The Product lead gets what holds people back as tasks. The Manager brings the verdict to the owner.
- Data: fit → {state: notTested|asked|close|proven|none, askedAt, asked, answered, veryDisappointed, line: 0.4, retention3m:{kept, of}, weeklyUse:{n, of}, wordOfMouth:{n, of}, segments[]:{name, very, of}, love[], blockers[]:{text, n, taskId?}, nextAskAt}.
- Survey: questions[5], the first is fixed and never edited so results compare over time. audience = paying customers + trials with two or more uses in 30 days. People who left or never used it are not asked. One email from the business mailbox, one reminder after five days. No reward. Answers stored without names.
- The verdict is read at 10 answers or more, and the page says how few answers there are. "Close" and "proven" are for a group when one group passes 4 in 10 and the whole does not.
- Sending the survey and asking for a talk are messages to real people: each waits for the owner's yes. Aiming at a group changes the plan (reader, ignore list) and marks waiting drafts as written for the old reader.
- Growth rule: while fit is not proven, paid ads keep their cap and new campaigns start at €5 a day. Raising the budget is money and waits for the owner.
- Before launch there is no fit test. The idea is checked by talks and deposits (Validation).
- Talk notes: {when, minutes, who: role and town only, before, saved, annoyed, ifGone, mayQuote}. Recording kept 30 days.
- States: Not tested, Survey, Change the questions, Sent, Default (close, decision waits), Aimed, Proven, No fit, No customers yet, Loading, Answers, Talks, Talks asked, One talk.

**UX suggestion**

Suggested: the fit verdict gates growth spend. The brief has validation before launch and nothing after it. Without a fit test, the growth pages would spend on a product nobody has checked. Original kept: growth works the same with fit "not tested".

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Fit` | Owner · Growth · Fit · Close, a decision waits | step | [R5-Fit.jpg](../screenshots/part1/R5-Fit.jpg) |
| `R5-Fit-Early` | Owner · Growth · Fit · Not tested yet | state | [R5-Fit-Early.jpg](../screenshots/part1/R5-Fit-Early.jpg) |
| `R5-Fit-Sent` | Owner · Growth · Fit · Survey sent, answers coming in | state | [R5-Fit-Sent.jpg](../screenshots/part1/R5-Fit-Sent.jpg) |
| `R5-Fit-Decided` | Owner · Growth · Fit · Aimed at one group | state | [R5-Fit-Decided.jpg](../screenshots/part1/R5-Fit-Decided.jpg) |
| `R5-Fit-Proven` | Owner · Growth · Fit · Proven for one group | state | [R5-Fit-Proven.jpg](../screenshots/part1/R5-Fit-Proven.jpg) |
| `R5-Fit-Low` | Owner · Growth · Fit · No fit yet | state | [R5-Fit-Low.jpg](../screenshots/part1/R5-Fit-Low.jpg) |
| `R5-Fit-None` | Owner · Growth · Fit · No customers yet | state | [R5-Fit-None.jpg](../screenshots/part1/R5-Fit-None.jpg) |
| `R5-Fit-Loading` | Owner · Growth · Fit · Loading | state | [R5-Fit-Loading.jpg](../screenshots/part1/R5-Fit-Loading.jpg) |
| `R5-Fit-Survey` | Owner · Growth · Fit · The survey | step | [R5-Fit-Survey.jpg](../screenshots/part1/R5-Fit-Survey.jpg) |
| `R5-Fit-Survey-Edit` | Owner · Growth · Fit · Change the questions | state | [R5-Fit-Survey-Edit.jpg](../screenshots/part1/R5-Fit-Survey-Edit.jpg) |
| `R5-Fit-Answers` | Owner · Growth · Fit · All answers | step | [R5-Fit-Answers.jpg](../screenshots/part1/R5-Fit-Answers.jpg) |
| `R5-Fit-Talks` | Owner · Growth · Fit · Customer talks | step | [R5-Fit-Talks.jpg](../screenshots/part1/R5-Fit-Talks.jpg) |
| `R5-Fit-Talks-Asked` | Owner · Growth · Fit · Two more asked | state | [R5-Fit-Talks-Asked.jpg](../screenshots/part1/R5-Fit-Talks-Asked.jpg) |
| `R5-Fit-Talk` | Owner · Growth · Fit · One talk | step | [R5-Fit-Talk.jpg](../screenshots/part1/R5-Fit-Talk.jpg) |
