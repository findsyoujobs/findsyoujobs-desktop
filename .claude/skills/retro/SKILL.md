---
name: retro
description: "Write a retrospective of the build of Finds you jobs: what landed, what failed and why, where the manager left the plan, and what changes now. Use it when the director asks for a retro or what happened since they last wrote, and when work stopped for more than 1 hour."
---

# Retro

The reader is the director. They want to see in 2 minutes whether the work goes the right way, and where to correct it. The manager writes the retro. It judges the manager first, and the builders after that.

## 1. Set the period

It starts at the director's last message, unless they name another start. Write both ends in India time. A retro of the whole build covers each day in 1 row.

## 2. Collect the numbers first

Take each number from a command on the same day, and never from memory or from an agent's summary.

| Number | Where it comes from |
|---|---|
| Pull requests that landed, by day and by type | `gh pr list --state all --json number,state,mergedAt,createdAt,title` |
| Pull requests that fell out of the merge queue, and the test that did it | The failed `merge_group` runs in `gh run list` |
| Verdicts: passed and failed, and the round of each branch | The verifiers' last messages |
| Real applications: sent, confirmed by a receipt mail, not confirmed, waiting for the candidate | The table `apply_runs` of the installed app, opened read only, and the applications mailbox |
| The gap between the installed app and `main` | `git log --oneline <installed commit>..public/main` |
| Hours in which no agent worked, and why | The times in the manager's own transcript |
| Parts of v0.1.0 with no screen or action on `main` | [Design section 19.8](../../../coding-agent/docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011) beside `ui/src` and `crates/core/src/dispatch.rs` |

Write "not read" where a number is missing. An application counts as confirmed only with its receipt mail.

## 3. Compare with the plan

Read each rule of [the manager's loop](../../../coding-agent/agents/manager.md#the-loop) and the director's messages of the period. For each one, write whether the manager kept it. Name each broken rule with its case. Then answer 4 questions:

1. Does a candidate have more now than at the start of the period, and what?
2. Which work did nobody ask for?
3. Which fault came back after a repair, and was the design wrong?
4. What waited for the director, and did they know?

## 4. Find causes

Take the 3 to 5 failures that cost the most time. Each one gets its cause with a proof, its cost in hours or rounds, and the change that stops it. Mark a cause without proof as a Hypothesis. An outside cause still gets an answer to "why did nobody notice?".

## 5. Change something the same day

Each lesson ends as 1 of these, or it is not a lesson: a check in code, a line in `coding-agent/agents/`, a corrected spec row, an order to an agent, or a question to the director. Link it. Look at the changes of the last retro too, and say which ones held.

## 6. Write it

The full text goes in the lab repo, as `coding-agent/evidence/<date>-retro/README.md`. This repo is public, so no name of an employer, no account and no personal detail of the candidate goes in it. The answer in chat has these parts, in this order, and fits on 1 screen:

1. 1 sentence: is the work on course, yes or no, and the reason.
2. What the candidate can do now that they could not before.
3. What failed, with the cause.
4. Where the manager went astray.
5. What changes now.
6. What only the director can do.

Say the bad news as plainly as the good news, and give no excuse.
