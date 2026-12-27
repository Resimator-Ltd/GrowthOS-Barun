# 5 Growth and sales, continued

Canvas: GrowthOS-platform, part 2. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Growth · Trials · From sign-up to paying

**Flow**

```
/business/:id/growth/trials → the path, with the leak → Read the change → the form now and suggested → Start the test → running, judged on paying
(one person on trial → offer a setup call → offered) (Change how people try it → Maya brings the numbers) (nobody on trial) (not launched yet) (loading)
```

**Handoff notes**

- Routes: /business/:id/growth/trials, /trials/form, /trials/person/:id
- Data: path → [{step, people, rate, note}] for trials that ended in the period, from the product events (form_opened, signed_up, connected, first_result_seen) and Stripe. valueMoment → {event, withinDays, paidWith:{n, of}, paidWithout:{n, of}}, shown as a hint until a test confirms it.
- On trial: [{id, role, town, day, of, state, flag: stuck|ending|onTrack}]. Role and town only, never a name.
- A change to the sign-up form is a product change: it runs as a test on half of the visitors, for a set time, and is judged on visitors who end up paying (visitor to trial times trial to paid), not on trials.
- The trial model (no card, card, free plan, money back) is a setting of the business. Changing it is a price and product change: the Manager brings numbers first, and people already on trial keep their terms.
- A setup call offer is a message to a real person and waits for the owner.
- States: Default (a change waits), Test running, Call offered, Model change asked, Nobody on trial, Not launched, Loading, The form, One person (Dialog), How people try it (Dialog).

**UX suggestion**

Suggested: the growth plan names the leak ("most left at the sign-up form") and nothing in the brief shows what is done about it. This part gives the leak a page, a test and an owner. Original kept: the plan page still shows the leak in one line.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Trials` | Owner · Growth · Trials · The path, a change waits | step | [R5-Trials.jpg](../screenshots/part2/R5-Trials.jpg) |
| `R5-Trials-Form-Changed` | Owner · Growth · Trials · The form test is running | state | [R5-Trials-Form-Changed.jpg](../screenshots/part2/R5-Trials-Form-Changed.jpg) |
| `R5-Trial-One-Offered` | Owner · Growth · Trials · Setup call offered | state | [R5-Trial-One-Offered.jpg](../screenshots/part2/R5-Trial-One-Offered.jpg) |
| `R5-Trials-Model-Saved` | Owner · Growth · Trials · Model change asked | state | [R5-Trials-Model-Saved.jpg](../screenshots/part2/R5-Trials-Model-Saved.jpg) |
| `R5-Trials-None` | Owner · Growth · Trials · Nobody on trial | state | [R5-Trials-None.jpg](../screenshots/part2/R5-Trials-None.jpg) |
| `R5-Trials-Before` | Owner · Growth · Trials · Not launched yet | state | [R5-Trials-Before.jpg](../screenshots/part2/R5-Trials-Before.jpg) |
| `R5-Trials-Loading` | Owner · Growth · Trials · Loading | state | [R5-Trials-Loading.jpg](../screenshots/part2/R5-Trials-Loading.jpg) |
| `R5-Trials-Form` | Owner · Growth · Trials · The sign-up form, now and suggested | step | [R5-Trials-Form.jpg](../screenshots/part2/R5-Trials-Form.jpg) |
| `R5-Trial-One` | Owner · Growth · Trials · One person on trial | step | [R5-Trial-One.jpg](../screenshots/part2/R5-Trial-One.jpg) |
| `R5-Trials-Model` | Owner · Growth · Trials · How people try it | state | [R5-Trials-Model.jpg](../screenshots/part2/R5-Trials-Model.jpg) |

## Owner · Growth · Trials · What a trial user is sent

**Flow**

```
/business/:id/growth/trials/messages → six messages, one waits → the message → Turn it on → on
(Ask for changes → Sofia rewrites it)
```

**Handoff notes**

- Routes: /business/:id/growth/trials/messages, /trials/messages/:id
- Data: messages → [{id, title, trigger:{event|day, onlyIf, stopsWhen}, state: on|waiting|rewriting|off, sent, did}]. One message per trigger, at most once per person.
- These are account messages, not marketing: they are sent to everyone on trial. Tips and news are a separate list with its own opt-out.
- The owner approves each message once. It is then sent to each person at its moment. Any change to the text sets it back to waiting.
- Every message passes the claims check against the evidence list before it can be approved.
- Rules checked by the Guard: real dates only, no ask to pay before the first value moment, a message stops the moment its condition is no longer true.
- Replies go to Support. She answers within her limits, or asks the owner.
- States: Default (one waits), Turned on, Being rewritten, One message, Ask for changes (Dialog).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Trials-Messages` | Owner · Growth · Trials · Messages, one waits | step | [R5-Trials-Messages.jpg](../screenshots/part2/R5-Trials-Messages.jpg) |
| `R5-Trials-Messages-Approved` | Owner · Growth · Trials · Message turned on | state | [R5-Trials-Messages-Approved.jpg](../screenshots/part2/R5-Trials-Messages-Approved.jpg) |
| `R5-Trials-Message-Asked` | Owner · Growth · Trials · Being rewritten | state | [R5-Trials-Message-Asked.jpg](../screenshots/part2/R5-Trials-Message-Asked.jpg) |
| `R5-Trials-Message` | Owner · Growth · Trials · One message | step | [R5-Trials-Message.jpg](../screenshots/part2/R5-Trials-Message.jpg) |
| `R5-Trials-Message-Ask` | Owner · Growth · Trials · Ask for changes | state | [R5-Trials-Message-Ask.jpg](../screenshots/part2/R5-Trials-Message-Ask.jpg) |

## Owner · Growth · Trials · Failed payments and leaving

**Flow**

```
/business/:id/growth/trials/payments → who pays, what failed, what happens next
(reminders off → Turn them on) (no payment failed) (Stripe cannot be read → sign in again)
```

**Handoff notes**

- Route: /business/:id/growth/trials/payments
- Data: from the payment provider, which is the source of truth. failed → [{role, town, reason, failedAt, tries, of, noticeSentAt, readOnlyAt}].
- Sequence: day 0 email and an in-product notice with one direct link to update the card; the provider retries on day 3, 5 and 7; day 7 second email; day 14 read-only with export; day 28 paused; data deleted 60 days later, after a notice 7 days before.
- Webhooks: start on a failed invoice payment, stop and restore on a paid invoice. Verify the signature, store each event id, and re-read the subscription state from the provider on every event.
- The notice in the product can be closed for the session and never blocks the product.
- Cancelling is one step in the product. One optional question. A pause is offered once, with cancel visible. No discount ladder.
- Growth OS reads payments and never sees or stores a card number.
- States: Default (one failed), Reminders off, No payment failed, Provider cannot be read.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Trials-Payments` | Owner · Growth · Trials · Payments, one failed | step | [R5-Trials-Payments.jpg](../screenshots/part2/R5-Trials-Payments.jpg) |
| `R5-Trials-Payments-Off` | Owner · Growth · Trials · Reminders are off | state | [R5-Trials-Payments-Off.jpg](../screenshots/part2/R5-Trials-Payments-Off.jpg) |
| `R5-Trials-Payments-None` | Owner · Growth · Trials · No payment failed | state | [R5-Trials-Payments-None.jpg](../screenshots/part2/R5-Trials-Payments-None.jpg) |
| `R5-Trials-Payments-Connect` | Owner · Growth · Trials · Stripe cannot be read | state | [R5-Trials-Payments-Connect.jpg](../screenshots/part2/R5-Trials-Payments-Connect.jpg) |

## Owner · Growth · Listings · The places buyers already look

**Flow**

```
/business/:id/growth/listings → five places, one draft waits → Read the listing → Send for review → in review → listed, with results
(Ask for changes) (the place asks for changes → send again) (not accepted → the fix) (a place needs a connection first → Build it → building) (Suggest a place → Nora checks it) (nothing looked at yet) (loading)
```

**Handoff notes**

- Routes: /business/:id/growth/listings, /listings/:placeId
- Data: places → [{id, name, kind: programMarketplace|directory|association|other, state: found|draft|inReview|changesAsked|listed|notAccepted|needsConnection|parked, why, next}]. listing → {placeId, name, oneLine, body, facts{}, pictures[], claims[], requirements[]:{text, who, state}, sentAt, answeredAt, results?}.
- The Platform scout reads each place's own partner pages and stores the rules with the date read. Rules change, so they are re-read before every send.
- A listing is published content: it passes the claims check and waits for the owner before it is sent, and again after any change.
- Partner agreements and terms are accepted by the owner on the place's own page. No agent accepts terms. The page shows a one-page summary and the link.
- A place that needs a connection first becomes a build request with its cost in developer time and what waits meanwhile.
- Reviews on directories follow the review rules of the business: invite every customer or none, nothing offered in return.
- Results per listing: seen, visits, trials, paying. Judged after six weeks on paying customers.
- Verified on 26 December 2026: Netvisor has a Marketplace of partner integrations and the partner is responsible for the connection. Procountor's partner program needs API certification, and the integration must be in use with at least two customers. Capterra's basic listing is free, and one listing also appears on GetApp and Software Advice.
- States: Default (a draft waits), Sent, Connection being built, Place suggested, Nothing looked at, Loading, One listing, Ask for changes (Dialog), In review, Changes asked, Not accepted, Listed, Build first (Dialog), Suggest a place (Dialog).

**UX suggestion**

Suggested: a listing that is not possible yet is not hidden. It becomes a build request that says what it costs and what waits, because "9 people asked for Procountor" is a product decision as much as a growth one. Original kept: the place stays in the list as "not possible yet".

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R5-Listings` | Owner · Growth · Listings · Five places, one waits | step | [R5-Listings.jpg](../screenshots/part2/R5-Listings.jpg) |
| `R5-Listings-Sent` | Owner · Growth · Listings · Sent for review | state | [R5-Listings-Sent.jpg](../screenshots/part2/R5-Listings-Sent.jpg) |
| `R5-Listings-Building` | Owner · Growth · Listings · Connection being built | state | [R5-Listings-Building.jpg](../screenshots/part2/R5-Listings-Building.jpg) |
| `R5-Listings-Suggested` | Owner · Growth · Listings · A place suggested | state | [R5-Listings-Suggested.jpg](../screenshots/part2/R5-Listings-Suggested.jpg) |
| `R5-Listings-None` | Owner · Growth · Listings · Nothing looked at yet | state | [R5-Listings-None.jpg](../screenshots/part2/R5-Listings-None.jpg) |
| `R5-Listings-Loading` | Owner · Growth · Listings · Loading | state | [R5-Listings-Loading.jpg](../screenshots/part2/R5-Listings-Loading.jpg) |
| `R5-Listing` | Owner · Growth · Listings · One listing, waits for you | step | [R5-Listing.jpg](../screenshots/part2/R5-Listing.jpg) |
| `R5-Listing-Ask` | Owner · Growth · Listings · Ask for changes | state | [R5-Listing-Ask.jpg](../screenshots/part2/R5-Listing-Ask.jpg) |
| `R5-Listing-Sent` | Owner · Growth · Listings · In review | step | [R5-Listing-Sent.jpg](../screenshots/part2/R5-Listing-Sent.jpg) |
| `R5-Listing-Fix` | Owner · Growth · Listings · The place asked for changes | state | [R5-Listing-Fix.jpg](../screenshots/part2/R5-Listing-Fix.jpg) |
| `R5-Listing-Rejected` | Owner · Growth · Listings · Not accepted | state | [R5-Listing-Rejected.jpg](../screenshots/part2/R5-Listing-Rejected.jpg) |
| `R5-Listing-Live` | Owner · Growth · Listings · Listed, with results | step | [R5-Listing-Live.jpg](../screenshots/part2/R5-Listing-Live.jpg) |
| `R5-Listings-Build` | Owner · Growth · Listings · Build the connection first | step | [R5-Listings-Build.jpg](../screenshots/part2/R5-Listings-Build.jpg) |
| `R5-Listings-Suggest` | Owner · Growth · Listings · Suggest a place | state | [R5-Listings-Suggest.jpg](../screenshots/part2/R5-Listings-Suggest.jpg) |
