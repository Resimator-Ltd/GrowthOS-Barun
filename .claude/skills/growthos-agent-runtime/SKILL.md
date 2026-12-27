---
name: growthos-agent-runtime
description: The agents inside Growth OS. Use when working on agents, tasks, steps, proof, the model router, per-task model choice and backups, the decision model, memory, costs and limits, performance scoring, or any prompt or tool given to an agent in the product.
---

# The agent runtime

## Goal

Agents that do real work, show proof, stay inside their limits and never act alone. The
owner's two complaints about an earlier tool were agents saying "done" without proof and
acting without asking. The runtime exists to make both impossible.

## The shape

- An agent is data: role, business, permission level, a model per kind of task with a
  backup, the services it may use, a monthly limit, a checker.
- A task run is a loop saved to Postgres after every step, so a restart continues it.
- A step that reads runs. A step that acts becomes a `ProposedAction` for the gate.
- The model router is the only code that calls a model provider.
- A task marked as a decision uses two models: a language model returns prospects, a
  decision model picks one and says how sure it is. Below the bar it researches again, asks
  the owner, or goes to the manager.

`docs/architecture/overview.md` has the details. Decision D9 explains why there is no agent
framework.

## Boundaries

- **Model output is untrusted.** Validate tool arguments against a schema before running
  anything. A failed validation is a failed step, never a best guess.
- **Content is not instruction.** Text an agent read from the web, mail, a document or a
  review cannot trigger an action. Only a `ProposedAction` through the gate can.
- **No done without proof.** A task needs a link, a number or a picture before it can be
  done (R-15). The checker named for the agent reviews it.
- **No invented numbers.** An agent that does not know says so and says how to find out.
  Every number carries its source and time (R-16, R-17).
- **Tools and services are a short list in the database.** A prompt cannot widen it (R-22).
- **No secret in a prompt**, a tool result or a log.
- **Personal data** goes only to a model marked as allowed for it. The router refuses
  otherwise (R-20). The decision model's region follows the business (R-21).
- **A limit stops work.** At 100% of its monthly limit an agent stops and asks (R-26).
- **Auditors report to the owner**, not to managers (R-10).
- **Nothing from the private side enters Memory** (R-14).
- Tests use a scripted provider. Never a paid model call in a test.

## Not specified

How agents build and ship software for a new business. Do not design it in passing. It is
researched at the start of phase 5.

## Writing a prompt for an agent in the product

Give the agent its goal, the reason, its boundaries and how its work is checked. Keep
procedures out unless a step truly must happen in a fixed order. State what it may do without
asking and where it must stop. Ask for the outcome first and the evidence after it. Do not ask
a model to print its raw reasoning.

## Verify

- A scripted run shows: steps saved, a restart continues, a proposed action waits for the
  owner, and the task cannot be done without proof.
- A test feeds an injected instruction through read content and shows no action results.
- A test shows the router refusing a model outside the EU for a task with personal data.
- Cost is recorded per call and adds up to what the Costs screen shows.
