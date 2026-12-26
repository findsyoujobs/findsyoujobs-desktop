# Settings: AI models

A user connects an AI provider here with an API key, and an address if it is not the provider's own. They test it, and they pick which model does each kind of work. The key goes to the computer's keychain, and the screen shows only its start and its last 4 characters.

## Sub-features

- `models-providers` has 1 box per company, and each way to connect the company stands in it, a plan above a key. Each way has 1 of the states "Not set up", "Not tested", "Testing", "Ready", "Not working", "Paused" and "Paused until" with a time. [Usage](./usage.md) drives the last one.
- `models-key` saves a key and checks it with 1 press of "Check key". The address is under "Advanced". The first provider gets all 9 kinds of work.
- `models-refused` shows "OpenRouter refused this key.", keeps the field for a new key open on the row, and never shows "Ready".
- `models-answered` shows the model that answered, its time and what the check cost.
- `models-routes` gives each kind of work its provider and its model, or "Off".
- `models-remove` forgets a provider and its key, and turns its work off.
- `models-kept` shows the provider, its last check and the routes again after a quit and a new start.

## How to get to it (user POV)

- Choose "Settings" in the sidebar, then "AI models" in the list of sections.

## Driving it with qa.py

Preconditions:

- **The fake server.** It gives 1 reply per request, in this order. 1 `refused` answers the check, and 1 answers the call for job titles, which the app makes by itself when a provider is first connected and the app has a resume. `models` answers the list the app reads after a check that worked.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve refused refused answer models > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- AI models is open: `qa.py click --run <run> --role button --name "Settings"`, then `qa.py click --run <run> --role button --name "AI models"`.

- **Read the empty screen.** Run `qa.py wait --run <run> --line 'heading "Providers"'`, then `qa.py shot --run <run> 1-no-provider`. 9 rows say "Not set up". All 18 lists under "Which model does each job" are disabled.
- **Give a key the server refuses.** Run `qa.py click --run <run> --role button --name "Add a key, OpenRouter"`, then `qa.py click --run <run> --role button --name "Advanced"`. Run `qa.py fill --run <run> --role textbox --name "API key" --value "sk-or-v1-fake-0123456789abcdef-BAD1"` and `qa.py fill --run <run> --role textbox --name "Address" --value "<fake>"`. Run `qa.py shot --run <run> 2-form`, then `qa.py click --run <run> --role button --name "Check key"` and `qa.py wait --run <run> --line alert`. The row has `sk-or-v1-…BAD1, in your keychain.`, `Not working`, `OpenRouter refused this key.` and an empty field "API key". Run `qa.py shot --run <run> 3-refused`.
- **Paste a good key.** Fill "API key" with `sk-or-v1-fake-0123456789abcdef-GOOD`. The address is kept. Run `qa.py click --run <run> --role button --name "Check key"` and `qa.py wait --run <run> --line 'text "The key works.'`. The line says that `anthropic/claude-haiku-5.5` answered, and that the check cost $0.000034. Run `qa.py shot --run <run> 4-answered`.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`, open AI models again, and wait for `button "Test, OpenRouter"`. Run `qa.py shot --run <run> 5-after-restart`. "Scoring jobs" still has OpenRouter and `anthropic/claude-haiku-5.5`. The line "OpenRouter: press Test to load its models." shows below the 9 kinds of work.
- **Confirm the key left no copy.** Run `grep -rl "fake-0123456789abcdef" <run>/data <run>/app.log`. It prints nothing.

## Gotchas

- Never type a real key, and never leave "Address" empty here. A check without the fake server's address calls the real provider.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- Each run has a keychain of its own, and `cleanup` deletes it. No run opens yours.
- macOS gives a key only to the binary that saved it. If you change the code after you connect a provider, start a new run. The launcher turns the keychain's dialogs off, so the old run gets an error and nobody gets a question.
- After its last scripted reply the fake server answers 599, which shows as `provider_error` or `unknown_reply`. Start it again with more replies, and give the provider its new address.
