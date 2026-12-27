# 8 The frame around it

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · First day · Sign in and first steps

**Flow**

```
/sign-in → link sent → /welcome → Connect a first tool → connected → Start a first business → /ideas
(wrong sign-in → error at the field) (passkey) (Skip for now → skipped steps wait)
```

**Handoff notes**

- Routes: /sign-in, /welcome
- Sign-in: POST /auth/link {email} → 204, always the same answer in timing. Unknown address shows the error at the field. Passkey: WebAuthn. No password exists.
- First day: GET /onboarding → {steps[3]:{id, done}}. Steps can be skipped and stay in Settings.
- States: Sign in, Wrong sign-in, Link sent, First day, Connect a tool (Dialog), One step done, Skipped steps.
- A11y: the sign-in form is one field and one button. Errors are tied to the field with aria-describedby.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R8-SignIn` | Owner · First day · Sign in · Default | step | [R8-SignIn.jpg](../screenshots/part1/R8-SignIn.jpg) |
| `R8-SignIn-Wrong` | Owner · First day · Sign in · Wrong sign-in | state | [R8-SignIn-Wrong.jpg](../screenshots/part1/R8-SignIn-Wrong.jpg) |
| `R8-SignIn-Sent` | Owner · First day · Sign in · Link sent | step | [R8-SignIn-Sent.jpg](../screenshots/part1/R8-SignIn-Sent.jpg) |
| `R8-FirstDay` | Owner · First day · First steps · Default | step | [R8-FirstDay.jpg](../screenshots/part1/R8-FirstDay.jpg) |
| `R8-First-Skipped` | Owner · First day · First steps · Skipped steps | state | [R8-First-Skipped.jpg](../screenshots/part1/R8-First-Skipped.jpg) |
| `R8-First-Connect` | Owner · First day · First steps · Connect a first tool | step | [R8-First-Connect.jpg](../screenshots/part1/R8-First-Connect.jpg) |
| `R8-First-Connected` | Owner · First day · First steps · One step done | state | [R8-First-Connected.jpg](../screenshots/part1/R8-First-Connected.jpg) |

## Owner · The frame · World map

**Flow**

```
/world → choose a business → /world?business=
(a region → by country and by business → All regions) (no users yet → launch checks)
```

**Handoff notes**

- Route: /world?business=&region=
- Data: GET /users/regions?business= → [{region, users, lat, lng, countries[], byBusiness[]}], updatedAt
- The map is a flat drawing on air. RegionTag sits beside its dot, never on top of another tag. The list on the right holds the same numbers.
- States: All businesses, One business, A region, No users yet.
- A11y: the list is the accessible form of the map. Each region is a button.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R8-World` | Owner · The frame · World map · All businesses | step | [R8-World.jpg](../screenshots/part1/R8-World.jpg) |
| `R8-World-One` | Owner · The frame · World map · One business | state | [R8-World-One.jpg](../screenshots/part1/R8-World-One.jpg) |
| `R8-World-Region` | Owner · The frame · World map · A region | step | [R8-World-Region.jpg](../screenshots/part1/R8-World-Region.jpg) |
| `R8-World-None` | Owner · The frame · World map · No users yet | state | [R8-World-None.jpg](../screenshots/part1/R8-World-None.jpg) |

## Owner · The frame · Settings and the emergency stop

**Flow**

```
/settings → Stop all agents → confirm → stopping → stopped → Start again, one team at a time
(connection lost while stopping → Try again) (Agents → company chart) (Costs and access) (Ctrl K → command menu → anywhere, call anyone, or stop)
```

**Handoff notes**

- Route: /settings
- Data: GET /settings → {look, language, alerts[4], morningCall:{time, days}}. PATCH /settings on change: Switch works at once, no Save button.
- Emergency stop: POST /stop-all {confirm:true}. The server refuses every agent action from that moment, so the stop holds even if this page loses its connection. GET /stop-all → {stopped, of}. Restart: POST /teams/:id/start, one at a time.
- States: Default, Confirm (Dialog), Stopping (progress), Stopped, Connection lost while stopping, Command menu.
- A11y: the danger Button is last in the tab order of its column and never the default action. CommandMenu: arrows move, Enter picks, Esc closes.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R8-Settings` | Owner · The frame · Settings · Default | step | [R8-Settings.jpg](../screenshots/part1/R8-Settings.jpg) |
| `R8-Settings-Live` | Owner · The frame · Settings · Turn on live trading | step | [R8-Settings-Live.jpg](../screenshots/part1/R8-Settings-Live.jpg) |
| `R8-Settings-Live-Confirm` | Owner · The frame · Settings · Turn on live trading, second confirmation | state | [R8-Settings-Live-Confirm.jpg](../screenshots/part1/R8-Settings-Live-Confirm.jpg) |
| `R8-Stop-Confirm` | Owner · The frame · Emergency stop · Confirm | step | [R8-Stop-Confirm.jpg](../screenshots/part1/R8-Stop-Confirm.jpg) |
| `R8-Stopping` | Owner · The frame · Emergency stop · Stopping | step | [R8-Stopping.jpg](../screenshots/part1/R8-Stopping.jpg) |
| `R8-Stopped` | Owner · The frame · Emergency stop · Stopped | step | [R8-Stopped.jpg](../screenshots/part1/R8-Stopped.jpg) |
| `R8-Stop-Offline` | Owner · The frame · Emergency stop · Connection lost | state | [R8-Stop-Offline.jpg](../screenshots/part1/R8-Stop-Offline.jpg) |
| `R8-Command` | Owner · The frame · Command menu · Open | step | [R8-Command.jpg](../screenshots/part1/R8-Command.jpg) |
