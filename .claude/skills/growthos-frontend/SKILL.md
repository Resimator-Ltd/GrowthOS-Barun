---
name: growthos-frontend
description: React and TypeScript work in Growth OS. Use when building or changing a route, a component, a fixture, the word catalogue, the day and night look, or anything that uses the Growth OS design system. Read growthos-frame-to-code first when the work starts from a frame.
---

# Frontend

## Goal

Screens that are the frames, made real: same components, same words, every state, working by
keyboard, in day and night.

## What is already decided

- React 18, TypeScript in strict mode, Vite. Server data comes only through the generated
  client in `frontend/src/api/`. Live changes come from the event stream.
- The design system is used as shipped (D6): `tokens.css`, `bundle.css`, `bundle.js` under
  `frontend/vendor/growthos/`, wrapped by the typed module in `frontend/src/ui/`. The page is
  wrapped in the class `go`. Types: `design/design-system/components/index.d.ts`.
- The 25 approved additions live in `frontend/src/additions/`, with the class names from
  `design/source/canvas-helpers.css`.
- Every word on screen comes from `frontend/src/messages/en.ts` (D11).

## Boundaries

- Never edit the vendored bundle. A missing component or prop is a question for the owner.
- No colour, size, radius or shadow that is not a token. No new component without asking.
- Pink (`turn`) means the owner must act, and nothing else. One brand button per view (R-35).
- Health is a shape and a word, never colour alone (R-36).
- No word typed into a component. Add it to the catalogue. New words follow R-37 and R-38:
  plain English, sentence case, no exclamation mark, no emoji, a button named by its outcome,
  a "keep" button on a destructive dialog.
- No hand-written type for a server response. If the client lacks it, the server is missing
  something.
- Money and dates are formatted in one place: €4,750, −€870 with a real minus sign, the
  owner's time zone (R-25).
- A number from a tool shows its age when it is older than 15 minutes (R-17).
- Ask before adding a package.

## States are tests

A screen is not done with its default state. The journey's handoff note ends with its list of
states. Each is a test that renders the route with a fixture built from the frame's example
data: loading as a skeleton in the final layout, empty with a way out, error with what
happened and what to do, connection lost with the age of the data.

Test what a user can see and do, through roles and names. Not internal state, not call
counts.

## Verify

- `just check` exits 0, with the command and exit code in the report.
- Each state named in the step has a test you watched fail first.
- `just test-one words` passes.
- The screen was opened in a browser in day and night, and compared with the screenshot.
- The keyboard path in the handoff note works. The accessibility check passes.
