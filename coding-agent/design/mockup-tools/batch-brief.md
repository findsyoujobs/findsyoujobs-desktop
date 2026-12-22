# Brief for a screen design batch worker

You draw 1 batch of findsyoujobs v0.1.0 screens in the Claude Design canvas "Finds you jobs v0.1.0 screens", slug 8a998608-5b57-46a9-84d3-a43400c9e739 (https://claude.ai/artifact/J7fTrrcW5i7gaza5C2hf1r). The coordinator names your batch.

## Read first

1. /Users/srinivasravi/.claude/plugins/cache/cursor-plugins/pstack/0.15.51/skills/poteto-mode/worker.md
2. /Users/srinivasravi/dev/findsyoujobs/.claude/skills/unslop/SKILL.md. All text on the canvas follows it: plain words, no em dashes, no semicolons.
3. /Users/srinivasravi/dev/findsyoujobs/coding-agent/plans/2026-12-14-screen-designs.md, in full. Its 5 rules apply to every screen. Its "Review decisions" section binds every batch: no toasts, the sidebar order, Search in the sidebar, Casey faces, Posting first, no manual approve or send, Save means "autopilot works on this job too".
4. /Users/srinivasravi/dev/findsyoujobs/coding-agent/specs/ui.md, and the spec for your batch's area in coding-agent/specs/.
5. The old app inventory: /Users/srinivasravi/dev/findsyoujobs-lab/coding-agent/evidence/2026-12-14-old-app-screens/screens.md, the sections for your screens and their screenshots. Fix each defect it names, and name the fix in your notes.
6. The T3 Code study: /Users/srinivasravi/dev/findsyoujobs-lab/coding-agent/evidence/2026-12-14-t3-code-ux/t3-ux.md, "Patterns to adopt".
7. The canvas type's SKILL.md (read_file path "SKILL.md").

## How to work in the canvas

1. Call list_files. Download the current project files with read_file `paths` into a fresh folder under /private/tmp/claude-501/-Users-srinivasravi-dev-findsyoujobs/77992f84-408e-4d98-9c2a-e9b57594a8eb/scratchpad/<your batch>/.
2. Reuse the batch 1 and 2 parts: Shell.dc.html (sidebar, tokens T, Casey panel), Icon, Mascot, CaseyFace, Brand. Read Shell.dc.html before you draw, and copy its tokens, type sizes and spacing exactly. Use the same dummy data: candidate Asha Raman, the same companies and jobs as Shell.dc.html. New data must agree with it, for example an application for Northwind Robotics follows that job's state.
3. Add a new row of boards below the last row in canvas.json, with a title1 note "N. <batch name>", and a teal notes block like the existing ones. The notes block has: old-app defects it fixes, T3 patterns it uses, assumptions, and decisions you made where the specs left room. Ask no open questions: decide, and write the decision and its reason in the notes. The maintainer comments on the canvas if he disagrees.
4. Each screen: light and dark, plus its empty, loading, populated and error states, and the 1024 by 680 window where layout changes. The error states must be reachable by a real user. Name the cause and the fix.
5. Update "Batch 1: start here" (Main.dc.html) only to add a link or line for your batch if it lists batches.
6. Publish with publish_files, mode "patch", base_version from list_files, in small sends. On a conflict, re-list and re-read before you send.
7. Do not delete or resolve any comment thread. Do not touch other artifacts.

## Check and report

Check each board as the type's SKILL.md allows: parse every file, run the render functions over each prop set, check for missing files and overlapping frames, and do the layout arithmetic. Report in under 350 words: the final version id, the boards added and changed, the decisions you made, a numbered test script for the maintainer (5 to 8 steps), and what stays unproven.
