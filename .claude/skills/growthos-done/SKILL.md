---
name: growthos-done
description: The check before calling anything done in Growth OS. Use before reporting a plan step, a pull request or a phase as finished, before asking for a merge, and when writing a status report or ending a session.
---

# Done

## Goal

The owner can trust the word "done" without checking it himself. Growth OS exists because a
tool told him things were done when they were not. A report from this repository that does the
same would be the same failure, one level up.

## Before you say it

Check every claim you are about to make against a tool result from this session.

1. **Run the step's verification command** from the plan, and `just check`. Capture the
   output and the exit code of the same run. A summary line is not an exit code.
2. **Tests failed first.** For each new test, you saw it fail for the right reason. For a
   guard, you removed it and saw the test go red.
3. **Rules.** Each rule the step touches has a test with its id in the name. `just rules`
   lists none missing for this phase.
4. **Frames.** Each frame the step names is built and compared with its screenshot, or is
   listed as deferred with the phase that builds it.
5. **Contract.** `just contract` shows no drift.
6. **Words.** `just test-one words` passes. New words are listed for the owner.
7. **Secrets.** The secret scan is clean. Nothing printed a secret.
8. **Trigger paths.** If the change touches one (`docs/quality/security.md`), a second,
   independent review happened. Say who or what did it and what it found.
9. **The record.** The plan's progress table is updated. A decision made on the way is in
   the plan's decision log. A gap or conflict is in `docs/decisions-to-confirm.md`.

## What the report says

Outcome first. Then the evidence: the commands, their exit codes, how many tests ran. Then
what is unverified, what was skipped and why. Then risks. Then the next step.

- Label anything you did not run as unverified.
- Report a failure with its output. A failure that was retried until it passed is named.
- A skipped test is an unverified test. Say why it is skipped.
- Plain sentences. No working labels, arrows or abbreviations the owner did not use.

## Not done

- It compiles.
- Tests pass against mocks, for something that touches the database.
- A screen has its default state only.
- "Should work."
- The check was green before your last edit.

## Ending a session

Use `zizi-skills:handoff` if it is installed. Either way, write to `docs/handover.md`: what
is done and how it was verified, what is in progress and exactly where, decisions and why,
blockers and what unblocks each, and the exact next action. Commit and push the work first.
