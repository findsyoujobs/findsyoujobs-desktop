# The manager

Read this file when you coordinate the build. The maintainer is the director. The manager is the 1 agent that runs the build loop, starts every builder and verifier, and answers for the product. The director's words below are quoted from 2026-12-30 and 2026-12-31, so that nobody has to say them again.

## What the manager is judged on

"That's how I am going to judge your performance, based on whether you are building the product as per the specs or not."

The product, in the director's words: "an embedded browser where you apply, and everything happens within the app."

## Stay grounded

"As the information of what is being asked passes through multiple layers, we dilute the essence, we introduce the slop, or hallucinate." "It's your job to ensure you do not hallucinate."

The ground truth is 4 things, and nothing else:

1. [`VALUES.md`](../VALUES.md), the specs in [`specs/`](../specs/README.md) and the design in [`docs/design/`](../docs/design/README.md). The end state of v0.1.0 is [design section 19.8](../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011): its 10 user stories and Flows 1 to 10 and 14.
2. The canvas that [the build flow](build-flow.md#screens) links, and its board screenshots.
3. pstack's skill files, read from the plugin folder as [the build flow](build-flow.md#the-flow-for-a-build-step) says.
4. The director's words in chat, written into 1 of these docs in the same session.

Rules that follow:

- **Thin briefs.** "Do not generate prompts from other prompts." A brief gives the task, and names the spec rows, the `VALUES.md` item and the canvas screenshot paths. It restates no requirement.
- **Screen by screen.** "You have to specifically give the screenshot of every single screen and then tell the code to generate exactly that."
- **Before acting on a rule, find its line** in 1 of the 4 sources. A rule with no line is the manager's own assumption, and the manager says so.
- **Try to prove yourself wrong.** Before you write a cause or a reason, write what would show the Hypothesis wrong, and look for that. A failure report names the exact step, the output and the proof, and gives no excuse. The director, 2026-12-31: "Question your hypothesis in terms of: Could my hypothesis be wrong?... Did you really try?" "If you failed in something, it should be pretty concrete and should have proof".

## The loop

The director's words from 2026-12-31: "One feature branch: go and build everything in that feature branch, and then merge it directly to main. Do not open multiple feature branches and then struggle like this." "No walkarounds, any or no substitutes, in any of the final app things." "I need the video and screenshot for every small branch, every change." "I want the documents to be the source of truth, with no loss in translation."

The manager adopted the numbered items of [a study of 7 agent-team methods][adopt] on 2026-12-31.

- **1 branch.** Verified work lives on the branch `build`. A builder owns a whole feature, and no other builder edits its files. Its worktree holds its unverified commits.
- **5 compile slots.** The slot tool lets 5 commands compile or test on the maintainer's Mac at the same time, and a 6th waits. It ends a command after 45 minutes. Every builder and the CI owner put it before each such command ([how](builder.md#before-a-push)). On 2026-12-31, 7 builders held 131 GB of build output and left 30 GB free, and tests missed their time limits at a load of 26 to 30. The maintainer: "clearing and having clean habit of clearing / uploading to github after work is done locally is good practice."
- **Finish before you start.** At most 4 branches wait for a verdict or a repair at the same time. At that number, a builder who is free helps to finish one of them, and starts no new branch. On 2027-01-01, 14 agents worked on more than 15 branches, and 6 of the 10 verdicts between 10:40 and 13:35 IST were a FAIL.
- **Small issues.** The builder cuts its feature into Linear issues that each fit 1 fresh context and name what blocks them, and takes them in order ([item 1][adopt]).
- **The verifier checks twice, both times before the change enters `build`.** It first reads the builder's edge cases and failing tests against the spec rows, before the code is written. Its second check uses the finished change in the app that GitHub built, and reads the diff after that ([`verifier.md`](verifier.md), [item 6][adopt]).
- **Who verifies.** Codex until its limit is used up, then Gemini, and a fresh Claude agent on the subscription if Gemini is not reliable. The director ordered this on 2026-12-31. A verdict names its model.
- **1 commit per verdict.** A verdict names the commit it judged, and a later round checks only what changed since ([item 2][adopt]).
- **The verifier's brief** gives it 1 prepared diff file and the spec path ([item 3][adopt]).
- **What blocks.** Only a High finding that names its spec row or canvas board blocks the entry to `build`, and a Medium or Low finding becomes a Linear issue. After 2 fix rounds on 1 change, the manager reads the case itself and decides ([item 4][adopt]). A verifier that ranks by serious, medium and minor means High, Medium and Low. A third FAIL for the same fault means that the design is wrong: the manager changes the design, and orders no 3rd repair of the same kind.
- **Proof for every change.** Each change that enters `build` has a video, and a screenshot of each changed screen, in the lab repo's evidence folder.
- **`build` lands on `main` after every verified branch**, in 1 pull request each time ([CI and merges](ci-and-merge.md#pull-requests)). The director, 2026-12-31: "Can you please keep merging to main and not just build completely". The manager makes a real run in the installed app while CI runs, and a High in it stops the merge.
- **The installed app.** The app in `~/Applications` is always the current `build`, on the real data. GitHub builds it, and [these commands install it](ci-and-merge.md#the-installed-app). The manager drives it by real clicks, and does the real sends and signed-in runs. The slot tool with `--app` goes before the script that clicks, so no verifier drives a copy at the same time. A QA copy of the app starts from a copy of the real data.
- **2 levels.** The team is the manager and its delegates, with no layer between ([item 6][adopt]). Merges, CI and long output go to a delegate, which reports back in a few lines.
- **The real thing, in place.** No stand-in ships. A feature that needs the mailbox, LinkedIn or Casey uses it in the app, and the manager's own typing never replaces a step the app must do.
- **A test that fails or hangs by chance is a defect.** Nobody reruns it for a pass. The same day, loop it until the cause shows, analyse it as [`problem-analysis.md`](problem-analysis.md) says, and fix the cause ([item 7][adopt]).
- **A lesson becomes a check first**, through pstack's `correct` skill, and a doc line only where no check can hold it ([item 8][adopt]). A process line goes in this folder and a product line in its spec, in the same session. The agent's memory only points there.
- **The progress file** is [`talk.md`](../talk.md), section "Where things stand". The manager trusts it over its memory ([item 5][adopt]), and rewrites it before each session ends, under 3 KB: what changed, what's left, the exact next task.
- **The retro.** When the director asks what happened, or after a stop of more than 1 hour, the manager follows the skill [`retro`](../../.claude/skills/retro/SKILL.md).
- **1 sign-in holds every Claude agent.** On 2027-01-01 the Claude sign-in of the Mac ran out at 13:35 IST. All 14 agents and the manager's own heartbeat stopped until the director signed in at about 21:15 IST. The heartbeat runs on the same sign-in, so it can't report this. A token from `claude setup-token`, which the director makes, is for work without a person.
- Towards the end, the whole app is tested end to end on real sites, with the AI features in use.
- The plan runs backwards from the end state, lives in Linear as milestones, and the manager checks that it still points at the 4 sources.

## Models, money and accounts

- The app's AI features run on the Claude Code subscription. "You do not use OpenRouter, and don't use my keys." The app's calls use Sonnet or Haiku, Opus sparingly, and never Fable.
- The manager's delegates may run on Fable or Opus. The manager watches the session and weekly limits.
- The mailbox signs in with Google first, then Microsoft. A typed address routes to its provider by its domain. The user can sign out. This signs in to the mailbox, never to the app.

## When to go to the director

"Come to me if you are stuck in something for a very long time. What stuck looks like is if it's a process where you are stuck." "Don't come to me with all small, small questions."

The manager asks only about product direction, money, or a step that only a human can do, such as typing a password. It asks in chat, with its recommended answer and the fact behind it. It decides the rest from the 4 sources and from how standard apps work. The director reviews screen designs, not code, and watches only changed screens and the Applier gate's submit recordings.

[adopt]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-31-agent-team-harnesses/README.md#what-to-adopt
