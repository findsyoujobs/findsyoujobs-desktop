# Casey

Casey is the app's chat agent. A round button in the corner of every screen opens its window over that screen. The user asks for something, and Casey does it with the same actions as the app's own buttons. The chat shows each step, the plan, what a step changed, and what stops Casey.

## Sub-features

- `casey-bubble` shows how many chats have an answer the user has not read.
- `casey-turn` shows the plan before it spends, each step as it runs, and the answer.
- `casey-undo` puts back a setting that Casey changed.
- `casey-stop` ends a turn that runs.
- `casey-limit` says that a spend limit holds the work Casey queued, and that work goes on once the user raises the limit.
- `casey-refused` says that the provider refused the key, and leads to a new key or another model.
- `casey-no-model` says that Casey needs a model, and sends nothing.
- `casey-job` keeps 1 chat for each job, opened from the job.
- `casey-level` sets how far Casey goes by itself in 1 chat.
- `casey-nudge` shows at most 1 line a day beside the button.

## How to get to it (user POV)

- Click the button "Open Casey" on any screen. "Ask Casey" on a job opens the chat about that job.

## Driving it with qa.py

Preconditions:

- **The fake server.** It answers each request with the next line you write to it, and with `scores` when no line waits. A line that starts with `{` is 1 answer of Casey's.

  ```sh
  cargo build -p findsyoujobs-fake-llm --example serve
  box="$(mktemp -d)"
  mkfifo "$box/say"
  sleep 7200 > "$box/say" &
  ./target/debug/examples/serve scores < "$box/say" > "$box/log" &
  ```

  The first line of the file `$box/log` is its address, `<fake>` below. Write the lines of a step before you send the message, because Casey asks at once.
- A fresh launch with jobs in the list, and the model set, as in "Get jobs" and "Set a model" of [Scoring](./scoring.md). `qa.py doctor --run <run>` prints no `FAIL` line.

- **See a turn.** Write these 3 lines to `$box/say`:

  ```sh
  cat > "$box/say" <<'LINES'
  {"say":"I count your jobs first.","plan":[{"step":"Count your jobs","tool":"jobs.list"},{"step":"Keep your activity for 30 days","tool":"settings.update"}],"call":{"tool":"jobs.list","args":{"limit":1}}}
  {"say":"Now the setting.","call":{"tool":"settings.update","args":{"operations_retention_days":30}}}
  {"say":"Done. I keep your activity for 30 days from now on."}
  LINES
  ```

  Click "Open Casey" and wait for `button "Find new jobs that fit me"`. Fill the textbox "Message Casey" with `Keep my activity for 30 days` and click "Send". Run `qa.py wait --run <run> --line 'button "Undo"'`. The log has `2 of 2 done` and the card `Before: 90. Now: 30.`. Run `qa.py shot --run <run> 1-turn`.
- **Undo.** Click "Undo", and wait for `text "Undone"` in its place. `sqlite3 -readonly "$data/findsyoujobs.sqlite" "SELECT operations_retention_days FROM settings"` prints 90, where `$data` is the run's data folder.
- **Stop a turn.** Write `held` to `$box/say`. Send `Find new jobs`. Wait for `text "Casey · working for`. The picture also has the seconds, which the page draws with its style. Wait until `sqlite3 -readonly "$data/findsyoujobs.sqlite" "SELECT count(*) FROM llm_calls WHERE state = 'sent'"` is 1 higher than before the message. Before that, no request has taken the line `held`, and the next message would wait on it. Click "Stop Casey", and wait for `text "You stopped Casey."`. The button is "Send" again.
- **Reach the limit.** Open Usage, fill "Spend limit a day, in dollars" with `0` and press `Enter`. Read 1 id with `sqlite3 -readonly "$data/findsyoujobs.sqlite" "SELECT id FROM jobs WHERE company = 'GitLab' LIMIT 1"`. Write these 2 lines, with the id in place of `<job>`:

  ```sh
  cat > "$box/say" <<'LINES'
  {"say":"I score it.","call":{"tool":"scoring.run","args":{"jobs":["<job>"],"price":{"each_usd":1,"provider":"openrouter","model":"anthropic/claude-haiku-5.5"}}}}
  {"say":"It waits for your limit."}
  LINES
  ```

  Click "Open Casey" and "New chat", wait for `button "Find new jobs that fit me"`, and send `Score 1 job`. Run `qa.py wait --run <run> --line 'text "Casey · paused, the spend limit is reached"'`. The plan has `Waiting`, and the alert has "Raise the limit". Run `qa.py shot --run <run> 2-limit`.
- **Raise it.** Set the limit back to `3` in Usage. Open Casey. The alert is gone, the plan has `1 of 1 done`, and `$box/log` has 1 more line `score <title>`.
- **Have the key refused.** Write `refused` to `$box/say`, and send `Try it`. Run `qa.py wait --run <run> --line 'heading "OpenRouter refused this key."'`. The header says `Casey · stopped, the key was refused`. Run `qa.py shot --run <run> 3-refused`. "Pick a model" opens the menu of the models, and "Paste a new key" opens Settings, AI models.
- **Take the model away.** Click "Remove, OpenRouter" there, and open Casey. The alert has "Casey needs a model to answer", and "Send" is disabled. Run `qa.py shot --run <run> 4-no-model`.

## Gotchas

- Never type a real key, and never leave "Address" empty. A run without the fake server's address pays the real provider for each message.
- Let Casey call no action that applies, sends or submits. The fake server's answers run the real actions, on real job sites.
- A line that you wrote and no request took stays in front of the next one. "Check key" takes a line too, so set the model before you write lines.
- A plan whose step names no action of Casey's is refused, and Casey asks again at once. That takes the next line.
- `qa.py launch` stops at an alert on the first screen, so raise the limit before you quit.
- `qa.py shot` waits until the window stands still. While Casey works, its face moves, so take that picture after the turn.
