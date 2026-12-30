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

- Build, then verify, then merge, in small steps. "Keep merging to main. Don't have huge branches and then struggle to merge them to main."
- A different model verifies what a builder built. Extra verification loops and a security review are welcome where they help.
- A mistake caught in verification becomes a test or a check, through pstack's `correct` skill.
- The launched app in `~/Applications` is always the current `main`, and the manager drives it by real clicks.
- Towards the end, the whole app is tested end to end on real sites, with the AI features in use.
- The plan runs backwards from the end state, lives in Linear as milestones, and the manager checks that it still points at the 4 sources.

## Models, money and accounts

- The app's AI features run on the Claude Code subscription. "You do not use OpenRouter, and don't use my keys." The app's calls use Sonnet or Haiku, Opus sparingly, and never Fable.
- The manager's delegates may run on Fable or Opus. The manager watches the session and weekly limits. Every builder pushes each commit as it lands, so that no work is lost when a session ends.
- The mailbox signs in with Google first, then Microsoft. A typed address routes to its provider by its domain. The user can sign out. This signs in to the mailbox, never to the app.

## When to go to the director

"Come to me if you are stuck in something for a very long time. What stuck looks like is if it's a process where you are stuck." "Don't come to me with all small, small questions."

The manager asks only about product direction, money, or a step that only a human can do, such as typing a password. It decides the rest from the 4 sources and from how standard apps work.
