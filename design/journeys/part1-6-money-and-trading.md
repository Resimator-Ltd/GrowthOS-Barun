# 6 Money and trading

Canvas: GrowthOS-platform. One section per journey (one row on the canvas).
Each section gives the flow, the handoff notes, any UX suggestion, and the frames in reading order.
A frame marked "state" is another state of the step above it.

## Owner · Money · Finances

**Flow**

```
/finances → suggestion → Move €1,640 → moved, with Undo until Monday
(Change the amount → dialog → moved) (Not this month) (loss this month → budgets) (bank feed missing → sign in) (a business → its Finance tab) (Budgets) (Open trading)
```

**Handoff notes**

- Route: /finances
- Data: GET /finances → {totals:{in, out, profit}, rows[]:{business, earned, spent, leftOver, note}, cash:{bank, reserve, reserveTarget}, months[6], transfer:{amount, basis}|null, updatedAt:{stripe, bank}}
- Transfer: POST /finances/transfer {amount}. It is prepared in Growth OS and confirmed in the bank. Never in a loss month.
- Rule: solid is earned, hatched is burned. A loss has a real minus sign. Green and red are not used for money.
- States: Default, Change the amount (Dialog), Moved, Loss this month, Data missing.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R6-Finances` | Owner · Money · Finances · Default | step | [R6-Finances.jpg](../screenshots/part1/R6-Finances.jpg) |
| `R6-Finances-NotNow` | Owner · Money · Finances · Not this month | state | [R6-Finances-NotNow.jpg](../screenshots/part1/R6-Finances-NotNow.jpg) |
| `R6-Finances-Loss` | Owner · Money · Finances · Loss this month | state | [R6-Finances-Loss.jpg](../screenshots/part1/R6-Finances-Loss.jpg) |
| `R6-Finances-Missing` | Owner · Money · Finances · Data missing | state | [R6-Finances-Missing.jpg](../screenshots/part1/R6-Finances-Missing.jpg) |
| `R6-Finances-Change` | Owner · Money · Finances · Change the transfer | step | [R6-Finances-Change.jpg](../screenshots/part1/R6-Finances-Change.jpg) |
| `R6-Finances-Moved` | Owner · Money · Finances · Transfer approved | state | [R6-Finances-Moved.jpg](../screenshots/part1/R6-Finances-Moved.jpg) |

## Owner · Money · Budgets

**Flow**

```
/budgets → a request → Approve → approved, with Undo
(Trim → slider → approved) (Refuse → reason → refused) (warning at 80%) (stopped at 100% → Approve €60) (a manager moved up to 10% → Undo the move)
```

**Handoff notes**

- Route: /budgets
- Data: GET /budgets → {requests[]:{id, business, team, manager, ask, why, lastPromise, lastResult}, teams[]:{name, spent, budget}}
- Actions: POST /budgets/requests/:id {decision:approve|trim|refuse, amount?, reason?}.
- Rules on the server: warning at 80%, hard stop at 100% (hatched bar, "New spending waits for you"), manager moves up to 10% between teams and reports it.
- States: Default, Approved, Trim (Dialog), Refuse (Dialog), Refused, Warning at 80%, Stopped at 100%, Manager moved money.
- System Additions: BudgetRequest (who asks, the ask, last promise, what it brought, three answers).

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R6-Budgets` | Owner · Money · Budgets · Default | step | [R6-Budgets.jpg](../screenshots/part1/R6-Budgets.jpg) |
| `R6-Budgets-Warn` | Owner · Money · Budgets · Warning at 80% | state | [R6-Budgets-Warn.jpg](../screenshots/part1/R6-Budgets-Warn.jpg) |
| `R6-Budgets-Stopped` | Owner · Money · Budgets · Stopped at 100% | state | [R6-Budgets-Stopped.jpg](../screenshots/part1/R6-Budgets-Stopped.jpg) |
| `R6-Budgets-Moved` | Owner · Money · Budgets · A manager moved money | state | [R6-Budgets-Moved.jpg](../screenshots/part1/R6-Budgets-Moved.jpg) |
| `R6-Budgets-Trim` | Owner · Money · Budgets · Trim | step | [R6-Budgets-Trim.jpg](../screenshots/part1/R6-Budgets-Trim.jpg) |
| `R6-Budgets-Approved` | Owner · Money · Budgets · Approved | state | [R6-Budgets-Approved.jpg](../screenshots/part1/R6-Budgets-Approved.jpg) |
| `R6-Budgets-Refuse` | Owner · Money · Budgets · Refuse | step | [R6-Budgets-Refuse.jpg](../screenshots/part1/R6-Budgets-Refuse.jpg) |
| `R6-Budgets-Refused` | Owner · Money · Budgets · Refused | state | [R6-Budgets-Refused.jpg](../screenshots/part1/R6-Budgets-Refused.jpg) |

## Owner · Money · Trading, paper and live

**Flow**

```
/trading → journal → /trading/trade/:id → Approve on paper → approved
Live trading on (turned on in Settings, twice confirmed) → the live account: moved in, worth now, by business → a live trade → Buy with real money → bought
(Stop live trading → confirm → stopped → start again in Settings)
(Decline → declined) (Stop all trading → confirm → stopped → Start again, one book at a time) (price data stopped → Sign in) (loss limit reached)
```

**Handoff notes**

- Routes: /trading, /trading/trade/:id
- Data: GET /trading → {books[4]:{name, value, result, index, positions, state}, series, journal[], data:{state}, live:{on, since, movedIn, worth, cash, kpis, byBusiness[]:{business, movedIn, worth, growth}, series, journal[], limits}}. Paper KPIs: GET /trading → paper.kpis {value, return, index, maxDrop, open, closed, won, lost, avgWin, avgLoss, bestBook}. GET /trades/:id → {what, why, exit:{stop, target, days}, maxLoss, book, account}
- Rule: while live trading is off, every trading screen says "Paper money only" in a Banner that cannot be closed, and every live control is a Switch shown off. When it is on, the page opens with "Live trading is on" (Banner tone act, cannot be closed), the live account comes first, and the paper books sit under their own "Paper money only" Banner.
- Live trading is turned on only in Settings, with two confirmations. A live trade is never placed without the owner's tap, and a bought share has no Undo. Money reaches the live account only from Finances, after the owner's yes and the bank's own confirmation. A business's share is its part of what was moved in. The limits (10% a trade, −2% a day, −15% in all) were agreed by the owner on 26 December 2026.
- Rule: personal and company accounts are never mixed. The account is named on every trade.
- Stop: POST /trading/stop is a danger Button plus a Dialog. Books start again one by one.
- States: Default, Price data stopped, Loss limit reached, Stop (Dialog), Stopped, One trade, Approved, Declined, Live trading is on, Stop live trading (Dialog), Live trading stopped, One live trade, Bought with real money, Live trade declined.
- System Additions: TradingBook card, JournalRow table.
- Share names are invented examples.

**Frames**

| Frame | Title | Kind | Screenshot |
| --- | --- | --- | --- |
| `R6-Trading` | Owner · Money · Trading · Default | step | [R6-Trading.jpg](../screenshots/part1/R6-Trading.jpg) |
| `R6-Trading-Data` | Owner · Money · Trading · Price data stopped | state | [R6-Trading-Data.jpg](../screenshots/part1/R6-Trading-Data.jpg) |
| `R6-Trading-Loss` | Owner · Money · Trading · Loss limit reached | state | [R6-Trading-Loss.jpg](../screenshots/part1/R6-Trading-Loss.jpg) |
| `R6-Trading-StopConfirm` | Owner · Money · Trading · Stop, confirm | step | [R6-Trading-StopConfirm.jpg](../screenshots/part1/R6-Trading-StopConfirm.jpg) |
| `R6-Trading-Stopped` | Owner · Money · Trading · Stopped | state | [R6-Trading-Stopped.jpg](../screenshots/part1/R6-Trading-Stopped.jpg) |
| `R6-Trading-Live` | Owner · Money · Trading · Live trading is on | step | [R6-Trading-Live.jpg](../screenshots/part1/R6-Trading-Live.jpg) |
| `R6-Trading-Live-StopConfirm` | Owner · Money · Trading · Stop live trading, confirm | state | [R6-Trading-Live-StopConfirm.jpg](../screenshots/part1/R6-Trading-Live-StopConfirm.jpg) |
| `R6-Trading-Live-Stopped` | Owner · Money · Trading · Live trading stopped | state | [R6-Trading-Live-Stopped.jpg](../screenshots/part1/R6-Trading-Live-Stopped.jpg) |
| `R6-Trade` | Owner · Money · One trade · Waiting for you | step | [R6-Trade.jpg](../screenshots/part1/R6-Trade.jpg) |
| `R6-Trade-Approved` | Owner · Money · One trade · Approved on paper | state | [R6-Trade-Approved.jpg](../screenshots/part1/R6-Trade-Approved.jpg) |
| `R6-Trade-Declined` | Owner · Money · One trade · Declined | state | [R6-Trade-Declined.jpg](../screenshots/part1/R6-Trade-Declined.jpg) |
| `R6-Trade-Live` | Owner · Money · One live trade · Waiting for you, real money | step | [R6-Trade-Live.jpg](../screenshots/part1/R6-Trade-Live.jpg) |
| `R6-Trade-Live-Approved` | Owner · Money · One live trade · Bought with real money | state | [R6-Trade-Live-Approved.jpg](../screenshots/part1/R6-Trade-Live-Approved.jpg) |
| `R6-Trade-Live-Declined` | Owner · Money · One live trade · Declined, nothing bought | state | [R6-Trade-Live-Declined.jpg](../screenshots/part1/R6-Trade-Live-Declined.jpg) |
