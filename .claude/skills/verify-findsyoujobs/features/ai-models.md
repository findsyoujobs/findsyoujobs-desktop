# Settings: AI models

A user connects an AI provider here with an API key, and an address if it is not the provider's own. They test it, and they pick which model does each kind of work. The key goes to the computer's keychain, and the screen shows only its start and its last 4 characters.

## Sub-features

- `models-providers` lists 9 providers. Each has 1 of the states "Not set up", "Not tested", "Testing", "Ready", "Not working", "Paused" and "Paused until" with a time. [Usage](./usage.md) drives the last one.
- `models-connect` saves a key and an address. The first provider gets all 9 kinds of work.
- `models-refused` shows "The AI provider refused your key." and the code `auth_failed`, and offers "Paste a new key".
- `models-answered` shows the model that answered, its time and what the check cost.
- `models-routes` gives each kind of work its provider and its model, or "Off".
- `models-remove` forgets a provider and its key, and turns its work off.
- `models-kept` shows the provider, its last test and the routes again after a quit and a new start.

## How to get to it (user POV)

- Choose "Settings" in the sidebar, then "AI models" in the list of sections.

## Driving it with qa.py

Preconditions:

- **The fake server.** It gives 1 reply per request, in this order. The first answers the call for job titles, which the app makes by itself when a provider is first connected and the app has a resume. `models` answers the list the app reads after a test that worked. The app reads no list before that, because this connection has a key and the user's own address.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  log="$(mktemp)"
  sleep 3600 | ./target/debug/examples/serve refused refused answer models > "$log" &
  ```

  The file `$log` then holds its address, `<fake>` below.
- A fresh launch. `qa.py doctor --run <run>` prints no `FAIL` line.
- AI models is open: `qa.py click --run <run> --role button --name "Settings"`, then `qa.py click --run <run> --role button --name "AI models"`.

- **Read the empty screen.** Run `qa.py wait --run <run> --line 'heading "Providers"'`, then `qa.py shot --run <run> 1-no-provider`. 9 rows say "Not set up". All 18 lists under "Which model does each job" are disabled.
- **Connect with a key the server refuses.** Run `qa.py click --run <run> --role button --name "Set up, OpenRouter"`, `qa.py fill --run <run> --role textbox --name "API key" --value "sk-or-v1-fake-0123456789abcdef-BAD1"` and `qa.py fill --run <run> --role textbox --name "Address" --value "<fake>"`. Run `qa.py shot --run <run> 2-form`, then `qa.py click --run <run> --role button --name "Save"` and `qa.py wait --run <run> --line 'text "OpenRouter Not tested"'`. The row has `sk-or-v1-…BAD1, in your keychain.` Run `qa.py shot --run <run> 3-connected`.
- **Test it.** Run `qa.py click --run <run> --role button --name "Test, OpenRouter"`, then `qa.py wait --run <run> --line 'text "OpenRouter Not working"'`. The row has `The AI provider refused your key.` and `auth_failed`. Run `qa.py shot --run <run> 4-refused`.
- **Paste a good key.** Run `qa.py click --run <run> --role button --name "Paste a new key, OpenRouter"`. Fill "API key" with `sk-or-v1-fake-0123456789abcdef-GOOD`. The address is still there. Choose "Save", wait for `text "OpenRouter Not tested"`, and choose "Test, OpenRouter". Run `qa.py wait --run <run> --line 'text "OpenRouter Ready"'`. The row says that `anthropic/claude-haiku-5.5` answered, and that the check cost $0.000034. Run `qa.py shot --run <run> 5-answered`.
- **Confirm it is kept.** Run `qa.py quit --run <run>` and `qa.py launch --run <run>`, open AI models again, and wait for `text "OpenRouter Ready"`. Run `qa.py shot --run <run> 6-after-restart`. "Scoring jobs" still has OpenRouter and `anthropic/claude-haiku-5.5`. The line "OpenRouter: press Test to load its models." shows below the 9 kinds of work.
- **Confirm the key left no copy.** Run `grep -rl "fake-0123456789abcdef" <run>/data <run>/app.log`. It prints nothing.

## Gotchas

- Never type a real key, and never leave "Address" empty here. A test without the fake server's address calls the real provider.
- `qa.py` snapshots show what a password box holds. The picture shows dots.
- Each run has a keychain of its own, and `cleanup` deletes it. No run opens yours.
- macOS gives a key only to the binary that saved it. If you change the code after you connect a provider, start a new run. The launcher turns the keychain's dialogs off, so the old run gets an error and nobody gets a question.
- After its last scripted reply the fake server answers 599, which shows as `provider_error` or `unknown_reply`. Start it again with more replies, and give the provider its new address.
