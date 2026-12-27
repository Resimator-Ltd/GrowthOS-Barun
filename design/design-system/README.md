# Growth OS

Growth OS is one person's second brain: a city where every business is a building, every industry is a district, and AI agents with names and faces do the work. The owner looks after it from an overview, walks into a building when something matters, and answers the questions that only they can answer.

**The idea: every number has a person behind it, and you can walk in and ask.**

## Principles

1. **Pink is your turn.** `turn` appears only where the owner must decide: `Question`, `Count`, the waiting state of `AgentState`, the ready step of `IdeaBelt`, and on the private side a post, a reply or a video that waits for a yes. If nothing waits, nothing is pink.
2. **Every agent is someone.** A face, a first name and a role, always together: `Face`, `AgentName`, `AgentRow`. Never a robot, a model name or a bare job title.
3. **Everything has a place.** Ideas live in the idea factory, unfinished businesses in production, running ones in their industry's district, the owner's own people at headquarters, and the owner's private life in the private home. `PlaceSign` names the industry first and its businesses under it.
4. **Health is a shape and a word.** Circle Good, triangle Watch, square Act (`Health`). The colour only helps.
5. **Solid is earned, hatched is burned.** `MoneyBar`, `MonthBars` and `RankList` never use green and red for money.
6. **A suggestion waits for a yes.** `Suggestion` states the problem, the gain, the cost and what the owner does. Nothing signs up, pays, sends or trades before the yes.
7. **Words sit on panels.** The city is a picture. Text, numbers and buttons go on `panel`, never on the picture itself. What went wrong gets the same room as what went well (`Results`).
8. **Private stays private.** The private side has its own page, house and team. Its emails, posts and numbers never appear in the overview figures, the business lists or the managers' morning call, and nobody invited to the businesses sees it. Only its count shows in the menu.

## Key decisions

| Decision | Token or part |
| --- | --- |
| The ground behind everything | `air` |
| The surface words sit on | `panel` |
| Text | `ink` |
| The brand colour: main button, signs, solid bars, calls | `brand` with `on-brand`. Luminous blue by day, pistachio by night |
| The one signal colour, your turn | `turn` |
| Doing well, need watching, need acting | `good`, `watch`, `act` with a shape and a word |
| The typeface | `font-display` and `font-text`, both Wix Madefor Display |
| How large numbers speak | `figure-lg`, `figure-md` |
| How round things are | `radius-md` for controls, `radius-lg` for cards, `radius-xl` for panels |
| How things are divided | one line of `seam` and space |
| The sign of the product | `Logo`, the galaxy |
| What floats | `shadow-1` over the city, `shadow-2` over the page |

Change one of these tokens and every component follows.

## Building with this system

When nothing says otherwise:

- Start from the closest screen in Screens: `OverviewScreen`, `BusinessScreen`, `FirstDayScreen`, `PrivateScreen`, `PhoneScreen`.
- Put `Sidebar` at the left of `air`, 20px from the edges, and one or more `Panel`s beside it, 14px apart.
- Divide a panel with `Section`. Don't put a panel in a panel.
- Use one `Button` with `variant: 'brand'` per view. The rest are quiet.
- Text is `ink`. Explanations are `ink-soft`. Body size is `ui`, 15px.
- Every page also works as a plain list, without the city.
- Every page has its empty, loading and offline state: `EmptyState`, `Skeleton`, `Banner`.
- Load `tokens.css`, then `components/bundle.css`, React 18 and `components/bundle.js`. Put everything inside an element with the class `go`. Components are on `window.GrowthOS`.

Compose before you add. Most needs are two or three existing parts. Add a component only when a real screen can't be made without it, and give it a preview and guidelines at the same time.

Stop and ask the owner before you:

- add a colour, or use `turn` for anything new
- add a health word, a stage or an agent state
- add a menu item
- let anything spend money, send a message, post in the owner's name or trade without a question
- show real customer names or faces

## Content

- Short, whole sentences in plain English. Sentence case everywhere.
- Say the number: "€212 since Monday, for 18 sign-ups", not "performing well".
- Name buttons by their outcome: "Raise it", "Keep €450", "Start it". Not OK or Submit.
- Name the person who asks: "Maya (Manager) needs your answer".
- Speak to the owner as "you". An agent speaks as "I" or "we".
- For a problem, say what happened, then what to do: "The card company asks for a new sign-in."
- Say when a number is a guess, an example or old: "Showing what we knew at 10:42."
- Money is €4,750 with a real minus sign for a loss, −€870. Times are 09:00. Dates are Friday 25 December.
- No exclamation marks, no emoji, no praise, no jokes in errors.
- Words we use: business, industry, agent, question, suggestion, idea, plan, goal. Words we don't: realm, workflow, pipeline, insight, node, prompt.

## Colour

**Pistachio, luminous blue and pink.** By day the whole city stands in pistachio light and blue does the work. At night the two change places: the ground and the panels turn deep blue and pistachio does the work. Pink is the same day and night, and only means your turn. Day and night are both complete. Day is the first theme.

- `air` is the city's light and the ground. `panel` is where words go. `tray` groups things inside a panel, and marks what is chosen.
- `ink` for text, `ink-soft` for explanations, `ink-faint` for placeholders and disabled text. All three pass 4.5 to 1 on `panel` and `tray`. On `air` use only `ink` and `ink-soft`.
- `brand` is the main button, every sign in the city, calls in the calendar, your side of a conversation and every solid bar. Text on it is `on-brand`. One brand button per view.
- `seam` is a thin divider and carries no meaning. `edge` outlines anything you can press or fill in and passes 3 to 1. `groove` is the empty part of a bar.
- `turn` is a fill with `on-turn` on it. Never use it as text or as a thin line. On white it reaches only 2 to 1, so it always comes with a word or a number.
- `good` is green, `watch` is dark yellow and `act` is red. They always come with their shape and a word, so nobody has to tell the colours apart.
- `act` is also for End call, for closing a business and for a field that is wrong.
- The `city-` colours are for the 3D picture and the cover only.

Never: gradients, glows, coloured shadows, a coloured edge on a card. No orange, terracotta, cream or beige, no purple, no black or grey ground, no single neon on black. The colour covers large areas: don't turn a page white with one small accent.

## Type

One family does everything: **Wix Madefor Display**, variable, weights 400 to 800, in `fonts/` with Latin and extended Latin. It is free to use under the SIL Open Font License. One family is a choice: the product is calm, and size and weight are enough. There is no fixed-width face, because nothing here is a code or a machine's number.

- Headings and figures are 600 with tight spacing: `display`, `title-lg`, `title-md`, `title-sm`, `figure-lg`, `figure-md`, `figure-sm`.
- Reading and controls are 15 to 16px: `body`, `ui`, with `body-strong` and `ui-strong` at 600.
- `small` (14px) for explanations and `caption` (13px) for times. Nothing below 12px.
- Figures always line up (`tabular-nums`).
- Use 400 and 600. 500 is only for menu items. Never 700 or 800.

## Space, shape and depth

- Spacing steps are 4, 8, 12, 16, 20, 24, 32 and 48. Inside a part use 4 to 12, inside a panel 16 to 24, between groups 24 and up.
- Corners follow size: `radius-xs` bars, `radius-sm` small marks, `radius-md` controls, `radius-lg` cards, `radius-xl` panels. Only faces, radio dots and the switch are round.
- Lines before shadows. A shadow means that something floats: `shadow-1` for signs over the city, `shadow-2` for menus, dialogs and toasts.
- Controls are 44px high. The 36px size has a 44px touch area.

## States

- Hover changes the ground to `tray`. Focus shows `focus-ring`, two rings, on every control.
- Chosen is `tray` with 600 weight. In a calendar it is solid `ink`.
- Disabled is `tray` with `ink-faint`. Say why nearby.
- Waiting is three dots and words. Never a spinner alone.
- After a choice, say what was done and offer Undo when it can be undone.

## Components

81 components, 5 example screens and 2 reference pages (motion and city colours). The components come in these groups: Agents, Your turn, Places, Money and progress, Team and calendar, Private side, Actions, Forms, Navigation, Layers, Feedback, Layout, Settings, Brand. The first six are the product's own. Each has a live preview and guidelines.

Left out on purpose, because no screen needs them yet: pagination, rich text, file upload, carousels, rating, breadcrumbs, multi-line charts, a video player or editor, statistics for posts. The 3D city itself is not a component here. Its source is the approved prototype, and its rules are in the section on the city and its people.

## Icons

[Tabler Icons](https://tabler.io/icons), outline, 1.75px line, MIT licence. 74 icons under names from this product, in `assets/Icons` and in the `Icon` component. An icon has one meaning. Industries have one icon each: `finance`, `food`, `home-services`, `health`. `linkedin`, `x-post` and `youtube` only say where something goes. Take new ones from Tabler's outline set.

## Logo and name

The logo is **the galaxy**: two arms of dots that turn around one centre. Close to the middle the dots join into one body. At the edge new ones keep leaving, so it never stops expanding. For this product it means many small businesses around one centre.

- Use `Logo` for the symbol and `Wordmark` with `symbol` for the symbol and the name. The name alone is `Wordmark`.
- The dots have one colour, `brand`, on `panel` and `air`. The centre is always white. In print with one ink the centre stays open. The app icon has a luminous blue ground, pistachio dots and a white centre.
- Leave a quarter of the height free on every side. The smallest size is 16px. At 20px and below it uses fewer dots and has no white centre.
- It can move in three ways. It **opens** once when the product opens, **expands** while agents work on something the owner asked for, and does both, one after the other, on the launch screen and in films. Everywhere else it is still.
- Never mirror it, tilt it, outline it, add a shadow or use pink in it.
- Finished files are in the Logo group of the assets. It has not been checked against registered trademarks.
