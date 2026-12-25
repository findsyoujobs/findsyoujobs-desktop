# Settings: AI models

A user connects an AI provider here: a plan they already pay for, through the maker's own command-line tool, or an API key. The same list shows in [onboarding](./onboarding.md). The app checks a key as soon as the user gives it. The key goes to the computer's keychain, and the screen shows only its start and its last 4 characters.

## Sub-features

- `models-providers` lists 13 providers in 8 rows, 1 per company. A company with a plan and a key opens and closes.
- `models-plan-found` puts a company whose plan is signed in first, with the account, the plan, "Ready" and "Connect".
- `models-plan-signed-out` says which command to type in Terminal, and offers "Try again".
- `models-plan-missing` shows a quiet line and "How to install".
- `models-key` saves a key and checks it with 1 press of "Check key". The address is under "Advanced". The first provider gets all 9 kinds of work.
- `models-refused` shows "OpenRouter refused this key.", keeps the field for a new key open on the row, and never shows "Ready". [Job search](./onboarding.md) then offers "Paste a new key" in place of the titles.
- `models-answered` shows the model that answered, its time and what the check cost, or that the plan covers it.
- `models-names-the-call` says before each press what call it starts and its likely cost: the check, "Test", and the 1 read of a kept resume by the first model. For a plan it says that the call costs nothing extra.
- `models-use-for-all` gives every kind of work to 1 provider.
- `models-routes` gives each kind of work its provider and its model, or "Off".
- `models-remove` forgets a provider and its key, and turns its work off.
- `models-kept` shows the provider, its last check and the routes again after a quit and a new start.

## How to get to it (user POV)

- Choose "Settings" in the sidebar, then "AI models" in the list of sections.

## Driving it with qa.py

Preconditions:

- **The fake server.** It gives 1 reply per request, in this order. 1 `refused` answers the check, and 1 answers the call for job titles, which the app makes by itself when a provider is first connected and the app has a resume. `models` answers the list the app reads after a check that worked.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve --bin fake_cli
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve refused refused answer models > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- **A fake Claude Code.** `fake_cli` acts as the tool whose name it has, and plays the runs of the `.json` file beside it. The app asks the user's shell where the tools are, so a fake shell hides every real tool.

  ```sh
  plans="$(mktemp -d)"
  cp target/debug/fake_cli "$plans/claude"
  cp .claude/skills/verify-findsyoujobs/features/claude-signed-in.json "$plans/claude.json"
  printf '#!/bin/sh\nprintf "\\nfindsyoujobs-path\\n%%s\\n" "%s:/usr/bin:/bin"\n' "$plans" > "$plans/shell"
  chmod +x "$plans/shell"
  ```
- A fresh launch with that shell: `SHELL="$plans/shell" qa.py launch`. Give each later launch the same `SHELL`. `qa.py doctor --run <run>` prints no `FAIL` line.
- Onboarding is over, by [the short way through](./onboarding.md#the-short-way-through).
- AI models is open: `qa.py click --run <run> --role button --name "Settings"`, then `qa.py click --run <run> --role button --name "AI models"`.

"Click" means `qa.py click --run <run> --role button --name "<name>"`. "Wait for" means `qa.py wait --run <run> --line '<line>'`.

- **Read the list.** Wait for `button "Connect, Claude Code"`. Anthropic is open, and Claude Code has `asha.raman@example.com · Max plan · nothing extra to pay` and "Ready". Under it stands "When you connect a provider, its model reads your resume 1 time to suggest job titles. This call uses your plan and costs nothing extra." The 18 lists under "Which model does each job" are disabled. Run `qa.py shot --run <run> 1-plan-found`.
- **Give a key the server refuses.** Click "Add a key, OpenRouter", then "Advanced". Run `qa.py fill --run <run> --role textbox --name "API key" --value "sk-or-v1-fake-0123456789abcdef-BAD1"` and `qa.py fill --run <run> --role textbox --name "Address" --value "<fake>"`. The form says "This call likely costs less than 2 cents." about the same read. Run `qa.py shot --run <run> 2-form`, then click "Check key" and wait for `alert`. The row has `sk-or-v1-…BAD1, in your keychain.`, `Not working`, `OpenRouter refused this key.` and an empty field "API key". Run `qa.py shot --run <run> 3-refused`.
- **Paste a good key.** Fill "API key" with `sk-or-v1-fake-0123456789abcdef-GOOD`. The address is kept. Click "Check key", and wait for `text "The key works.`. The line says that `anthropic/claude-haiku-5.5` answered, and that the check cost $0.000034. Run `qa.py shot --run <run> 4-answered`.
- **Connect the plan.** Anthropic is closed now, so read the name of its button in the snapshot. It starts with "Anthropic Claude Code · asha.raman@example.com". Click it, then click "Connect, Claude Code", and wait for `button "Use for all work, Claude Code"`. Every kind of work still has OpenRouter. Click "Use for all work, Claude Code". Every kind of work has Claude Code and `claude-haiku-5-5`.
- **Check the plan.** Click "Test, Claude Code", and wait for `text "claude-haiku-5-5 answered`. The line ends with `Your plan covers the check.` Run `qa.py shot --run <run> 5-plan-answered`.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `SHELL="$plans/shell" qa.py launch --run <run>`, open AI models again, and wait for `button "Test, Claude Code"`. "Scoring jobs" still has Claude Code. Run `qa.py shot --run <run> 6-after-restart`.
- **Confirm the key left no copy.** Run `grep -rl "fake-0123456789abcdef" <run>/data <run>/app.log`. It prints nothing.

## Gotchas

- Never type a real key, and never leave "Address" empty here. A check without the fake server's address calls the real provider.
- Never launch without the fake shell when a recipe connects or tests a plan. "Test" and every kind of work run the real tool with a prompt, which spends the user's plan. Without the fake shell the app only asks each real tool who is signed in, which is free.
- The app looks for the tools again when its window gets the focus, and on "Try again". To play a signed-out tool, change `$plans/claude.json`. To play a missing one, delete `$plans/claude`.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- Each run has a keychain of its own, and `cleanup` deletes it. No run opens yours.
- macOS gives a key only to the binary that saved it. If you change the code after you connect a provider, start a new run. The launcher turns the keychain's dialogs off, so the old run gets an error and nobody gets a question.
- After its last scripted reply the fake server answers 599, which shows as `provider_error` or `unknown_reply`. Start it again with more replies, and give the provider its new address.
