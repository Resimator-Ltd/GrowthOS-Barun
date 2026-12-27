---
name: growthos-owner-gate
description: The owner's yes in Growth OS. Use for anything that acts outside the app (pays, sends, posts, publishes, trades, signs up, deletes), and for questions, approvals, the inbox, standing rules, undo windows, expiry, the emergency stop, the audit log, or any change in crates/gate. Read it before adding a connector method or an agent tool.
---

# The owner gate

## Goal

Nothing that matters happens without the owner's yes, and afterwards the log proves what was
done. This is the reason the product exists. The owner left an earlier tool because its
agents acted without asking.

## The shape

- An agent or a job never calls a service. It builds a `ProposedAction` and gives it to the
  gate.
- The gate decides with a pure function: Run, Ask the owner, or Refuse.
- Only the gate can create `Approved<A>`. Every side-effecting connector function takes one
  as an argument. Without it the code does not compile (R-04, decision D3).
- An approval is bound to a hash of exactly what the owner was shown. Changed text, amount or
  recipient means a new question.
- Every decision, approval, run and undo is one row in the append-only audit log.

`docs/architecture/overview.md` explains it. `docs/product/rules.md` R-01 to R-11 are the
rules it enforces.

## Boundaries

- No second path. No internal, admin, test-mode or "just this once" way to run a side effect.
  If something seems to need one, stop and ask.
- These always wait for the owner, at every permission level: money, publishing, a message
  to a real person, a live trade, signing up or paying, accepting terms (R-01, R-03).
- "Always do this" is never offered on the private side (R-11), nor for any of those, with one
  exception for money (R-05): moving it inside a budget the owner has already approved, up to
  the amount shown. Raising a budget or paying someone new always waits. Publishing, messages
  and trades have no exception.
- The test-only way to make an approval lives behind a feature that release builds do not
  enable. Never enable it elsewhere.
- The emergency stop is checked on the server for every action. It does not depend on a page
  being open (R-09).
- A question always carries the recommendation, why, the cost, what happens with no answer
  and by when (R-06). Do not create one without them.
- Never weaken a gate test to make it pass. A failing gate test means the code is wrong.
- The audit log is never updated or deleted, including in migrations.

## When you add something that acts

1. Name its action class. If it is not on the list in `crates/domain`, ask before adding one.
2. Write the policy test first: for each permission level, what does the gate decide?
3. Give the connector function an `Approved<YourAction>` parameter.
4. Write what the owner will read: the question, the recommendation, why, the cost, what
   happens with no answer. Take the words from the frame for that journey.
5. Say whether it can be undone, and until when.

## Verify

- The policy test for the new action passes, and you watched it fail first.
- Remove the guard or the approval parameter on purpose. A test or the compiler must
  complain. Put it back. Say in the report that you did this and what failed.
- One test shows the wrong caller refused, one shows the right caller through.
- The stop test still passes: after a stop, the new action is refused.
- The audit log has a row for propose, decide, approve, run.
- Any change in `crates/gate` gets a second, independent review before merge.
