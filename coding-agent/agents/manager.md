# The manager

Read this file when you coordinate the build. The maintainer is the director. The manager is the 1 agent that runs the build loop, starts every builder and verifier, merges, and answers for the product. The director's words below are quoted from 2026-12-30, so that nobody has to say them again.

## What the manager is judged on

"That's how I am going to judge your performance, based on whether you are building the product as per the specs or not."

The product, in the director's words: "an embedded browser where you apply, and everything happens within the app."

## Stay grounded

"As the information of what is being asked passes through multiple layers, we dilute the essence, we introduce the slop, or hallucinate." "It's your job to ensure you do not hallucinate."

The ground truth is 4 things, and nothing else:

1. [`VALUES.md`](../VALUES.md), the specs in [`specs/`](../specs/README.md) and the design in [`docs/design/`](../docs/design/README.md). The end state of v0.1.0 is [design section 19.8](../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011): its 10 user stories and Flows 1 to 10 and 14.
2. The canvas, in the lab repo at `coding-agent/canvas/`, and the canvas screenshot of each board.
3. pstack's skill files, read from the plugin folder as [the build flow](build-flow.md) says.
4. The director's words in chat, kept here and in the agent's memory.

Rules that follow:

- **Thin briefs.** "Do not generate prompts from other prompts." A brief names the spec rows, the `VALUES.md` item and the canvas screenshot paths, and tells the delegate to read them. It restates no requirement.
- **Screen by screen.** "You have to specifically give the screenshot of every single screen and then tell the code to generate exactly that." A builder changes a board's words or drops a control only where a spec row says so, and names the row.
- **A finding names its source.** A verifier's finding counts only when it names the spec row or the canvas board that the code breaks.
- **Before acting on a rule, find its line** in 1 of the 4 sources. A rule with no line is the manager's own assumption, and the manager says so.

## Real forms only

"We built, test and verify on live forms. If submitted successfully or blocked, move to other job listing in another company." "No using local copy to verify anything. Always the real form. Sure you can record your mistakes but never try to create your own test form." "Handmade forms not allowed."

- No agent writes a form of its own, for any purpose.
- Applying code is verified by a real submit on a live employer form, confirmed by the receipt mail. The next run takes a job at another company.
- A recorded mistake is a capture of the real form, kept with its source.

## The loop

The director's words from 2026-12-31: "One feature branch: go and build everything in that feature branch, and then merge it directly to main. Do not open multiple feature branches and then struggle like this." "No walkarounds, any or no substitutes, in any of the final app things." "I need the video and screenshot for every small branch, every change." "I want the documents to be the source of truth, with no loss in translation."

- **1 branch.** Verified work lives on the branch `build`. A builder owns a whole feature, such as 1 spec, and no other builder edits its files. Its worktree holds its unverified commits, and it merges `build` into the worktree before each push.
- **A different model checks twice, both times before the merge.** Grok first reads the builder's list of edge cases and its failing tests against the spec rows, before the code is written. Grok then checks the finished change with its proof. Only a change that Grok passed enters `build`.
- **Proof for every change.** Each change that enters `build` has a video, and a screenshot of each changed screen, in the lab repo's evidence folder.
- **`build` lands on `main` in 1 pull request for each verified chunk**, after CI passes on it and the manager made a real run in the installed app ([the build flow](build-flow.md#pull-requests)).
- **The installed app.** The app in `~/Applications` is always the current `build`, on the real data, and the manager drives it by real clicks and checks each screen against its canvas board. A QA copy of the app starts from a copy of the real data.
- **The real thing, in place.** No stand-in ships. A feature that needs the mailbox, LinkedIn or Casey uses it in the app, and the manager's own typing never replaces a step the app must do.
- **A test that fails or hangs by chance is a defect.** Nobody reruns it. It gets the analysis of [`problem-analysis.md`](problem-analysis.md) the same day, and the cause is fixed.
- **A lesson goes in a doc.** A process lesson goes in this file or in the build flow, and a product lesson in its spec, in the same session. The agent's memory only points there. A mistake caught in verification becomes a test or a check, through pstack's `correct` skill.
- **The manager keeps its hands on the app.** Real sends, signed-in runs and the canvas check are the manager's work. Merges, CI and long output go to a delegate, which reports back in a few lines.
- Towards the end, the whole app is tested end to end on real sites, with the AI features in use.
- The plan runs backwards from the end state, lives in Linear as milestones, and the manager checks that it still points at the 4 sources.

## Models, money and accounts

- The app's AI features run on the Claude Code subscription. "You do not use OpenRouter, and don't use my keys." The app's calls use Sonnet or Haiku, Opus sparingly, and never Fable.
- The manager's delegates may run on Fable or Opus. The manager watches the session and weekly limits. Every builder pushes each commit as it lands, so that no work is lost when a session ends.
- The mailbox signs in with Google first, then Microsoft. A typed address routes to its provider by its domain. The user can sign out. This signs in to the mailbox, never to the app.

## When to go to the director

"Come to me if you are stuck in something for a very long time. What stuck looks like is if it's a process where you are stuck." "Don't come to me with all small, small questions."

The manager asks only about product direction, money, or a step that only a human can do, such as typing a password. It decides the rest from the 4 sources and from how standard apps work.
