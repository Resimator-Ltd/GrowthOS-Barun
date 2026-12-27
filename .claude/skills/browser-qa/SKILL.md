---
name: browser-qa
description: Check a Growth OS screen in a real browser before its pull request is merged, or after a deploy to staging. Covers errors, the keyboard, accessibility, day and night, and the comparison with the frame.
---

# Browser check

Playwright drives the browser. Run against this machine or staging, never production, with
example data only. No step may send, pay or publish: outside services are fakes here.

## 1. It loads

- No error in the console. No failed request.
- Take a screenshot at 1440 wide, the width of the frames. The phone layout is not designed, so
  do not judge narrow screens.

## 2. It works

- Every link and button leads somewhere that exists, or is listed as deferred.
- Every form with good input, bad input and no input.
- The whole journey by keyboard alone, with the focus always visible.

## 3. It looks like the design

- Put the screenshot beside the frame in `design/screenshots/`, in day and in night.
- Compare layout, words, component choice and the one brand button (R-35). A difference is a
  defect unless it is written down as a decision.
- With no frame to compare with, say "not compared". Never call that a pass.

## 4. Everyone can use it

- Run axe on every screen and state. It finds only part of what can be wrong, so a clean run does
  not prove the screen accessible. Say what you checked by hand.
- Contrast 4.5 to 1 and targets of 44 px (R-39). Reduced motion respected.

## Report

Each check with its result: passed, failed or not checked. For a failure: the screen, the steps
and the screenshot. End with ready, ready after fixes, or not ready.
