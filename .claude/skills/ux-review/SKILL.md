---
name: ux-review
description: "Decide which words of Finds you jobs stay on a screen and which go in a hint, and measure a screen from the running app. Use it before you write or change any text, button, dialog or question of the app, when you judge a changed screen, and for a UX pass over the whole app."
---

# UX review

Follow sections 1 to 4 when you change a screen. Follow sections 5 and 6 when you judge one. The director set these rules on 2027-01-01: "So much text. I don't know what to read, what to prioritize." <!-- voice-ok -->

A hint is the small text that shows when the pointer rests on a control or the keyboard focus reaches it. The specs call it a tooltip.

## 1. Where a text goes

Ask these questions about each text, in order. Stop at the first "yes".

1. Is it an error, or something the app did on the candidate's behalf? It stays on the screen. Never hide it in a hint.
2. Does it repeat its label, or what the screen already shows? Delete it.
3. Does it say what a button does, what it costs or which calls it makes? It goes in the hint of that button.
4. Is it a fact: a number, a time, a name or a source? It stays, in as few words as it takes. "Last scan: 9:00 AM" stays, and "The schedule started this scan." goes.
5. Does the candidate need it before they act, and can't the name of the control tell it? It stays, as 1 sentence. "Nobody can take it back after the submit." and "Applications go out under your name with no click" are 2 of these.
6. Everything else goes in the hint of the control it is about. If it is about no control, delete it.

Then check the hint:

- It adds something to the name of its control. A hint that only repeats a name belongs on an icon button alone.
- A disabled button can't take the keyboard focus. So what is missing stays on the screen beside it, such as "Add your resume to go on."
- Nothing that the candidate must press, copy or answer is in a hint.

## 2. What comes first

- Name the 1 thing on the screen that matters most to the candidate now. It stands first, and nothing else has its weight.
- Each view has 1 primary button, the one filled with the accent colour. A dialog is a view of its own.
- The same act has the same name on every screen. 2 acts never share a name.

## 3. Never hand over a task

Before the app asks the candidate anything, it looks for the answer in the resume, the saved facts, the mailbox and the page. Then it does 1 of these 3:

| The app found | What the candidate sees |
|---|---|
| 1 answer | No question. The screen says what the app did |
| More than 1 answer | What the app checked, what it found, and a choice between the finds |
| Nothing | What the app checked, and when it looks again by itself. It asks only if the work can't go on without the candidate |

"Was it sent? Look in your mail." breaks this rule, because the app can read the mailbox.

## 4. Dialogs

Use a kind that exists in [`Dialog.tsx`](../../../ui/src/Dialog.tsx): a window in the middle with a title, a window as large as the screen, or a popover beside its button. An action that can be undone acts at once, with no dialog. A new kind needs its reason in the report, and the manager's "go" before its code.

## 5. The measurements

Start the app with [`verify-findsyoujobs`](../verify-findsyoujobs/SKILL.md) at 1280 by 800, in light and in English. Run `qa.py shot` on each screen. It saves `<name>.png`, and `<name>.txt` with the role, the name and the state of each part. Measure from those 2 files:

| What | How |
|---|---|
| **Clicks from Discover** | Start on Discover, and count the `qa.py click` steps until the screen shows. Count the shortest way |
| **Words on the screen** | Count the words that the picture shows, from the texts in the `.txt` file. Leave out the posting, the resume, mails, messages, and the candidate's own data. Leave out the sidebar too, except in its own row. The name of an icon button is in the `.txt` file but not in the picture, so it does not count |
| **Primary buttons** | Count the buttons in the picture that have the accent fill. More than 1 in a view is a finding |
| **Looks like a button and is not, or the other way** | List what looks pressable in the picture: a fill, a border or a shadow around a word. Each one must be a `button`, `link`, `switch`, `combobox` or `radio` in the `.txt` file. Then look up each `button` line in the picture. Report a control with no sign that it can be pressed |
| **The hint shows** | For each button with a hint, rest the pointer on it and take a picture. Then reach it with the Tab key and take another. Press Esc, and the hint is gone. `qa.py` has no pointer and no Tab, so use real input [as the verifier does](../../../coding-agent/agents/verifier.md#click-type-and-film) |
| **Cut text** | Look for "…" and for letters cut at an edge. Repeat in German, whose words are long, and at 1024 by 680. `qa.py` can't resize the window, so drag its corner with real input, or write "not measured". The whole text must show somewhere, such as in the opened card |
| **1 act, 2 names** | List every button name of every `.txt` file with the act that follows the press. Report an act with 2 names, and a name with 2 acts |

Report each number with its picture. Measure a changed screen before and after the change. Write "not measured" where you could not measure, and never an estimate.

## 6. The limit of a UX pass

- It fixes words, the place of a text, and hints. It changes no colour, type, spacing or layout.
- It changes only the screens that its brief names.
- Anything larger is a finding for the manager: the screen, the measurement, what it costs the candidate, and the smallest fix.
- A changed or removed text changes in all 13 files of `ui/src/i18n/locales/`. Delete the keys that nothing uses.
- [`specs/ui.md`](../../../coding-agent/specs/ui.md) changes in the same commit as the words it quotes.
