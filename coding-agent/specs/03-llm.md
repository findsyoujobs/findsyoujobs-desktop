# Step 3: LLM access and the cost ledger

## 1. Outcome

The user connects the LLM they already pay for: a signed-in `claude` command, an API key, or a model on this computer. They test it with 1 click, pick which model does each job, and see every call's tokens, dollars and the source of each cost on Usage. Every later step that calls a model goes through `llm::complete`, and every call lands in 1 ledger. The [plan for step 3][plan] splits the work into pull requests.

## 2. Scope

**In.** The `llm` module of the core: 1 `complete` call over 2 HTTP wire formats and 3 commands, the provider presets, routing per kind, retries, holds, the circuit, the price list, the cost ledger and the spend limits. Casey's questions, step 2's T2.13, because a refused key and a spend limit are the first questions. Settings, AI models. Usage. Activity's Cost column. The AI lanes in the runner.

**Out.**

- The Prompts pane: step 6, with the first prompt kind, `score`.
- Jev's decisions client: step 6, where scoring first calls it. It calls `complete`.
- An image in a request, with `no_vision`: step 11, its first caller.
- Tool calls: none. Casey replies with 1 JSON object per step ([R13.3][r13-3]).
- The chat list and the per-chat model: step 13.

## 3. What the old app teaches

| Read | What it holds |
|---|---|
| `sidecar/app/registry/engine_config.py` | 7 HTTP providers (anthropic, openrouter, openai, local, zai, zai-coding, opencode), 3 CLI providers (claude-cli, codex-cli, antigravity-cli), the routed kinds `score, tailor, cover, extract, draft, apply, chat`, the "AI off" route, provider key verification |
| `sidecar/app/registry/engines_http.py` | The Anthropic Messages and OpenAI-style clients, OpenRouter's reported `usage.cost`, the price map with "unknown stays unknown", a 20 MB response cap, the user agent |
| `sidecar/modules/_shared/claude_engine.py` | `claude -p --model <m> --output-format json --append-system-prompt <s>`, prompt on stdin, `ANTHROPIC_API_KEY` and `ANTHROPIC_AUTH_TOKEN` removed so the call bills the subscription, `total_cost_usd` read from the JSON |
| `sidecar/modules/_shared/cli_engines.py` | `codex exec --json --sandbox read-only --skip-git-repo-check` in an empty folder, the JSONL parse; `agy -p` (experimental, plain text) in a temp folder; killing the whole process group on timeout (old app F-L9) |
| `sidecar/modules/_shared/completion_retry.py` | 3 attempts, full-jitter exponential backoff, `Retry-After` honoured but capped, fail fast on a deterministic error, cancel checked while waiting |
| `sidecar/app/runner/circuit.py` | Per provider: 5 consecutive failures open the circuit, 60 s later 1 probe goes through; a rejection never counts as a failure |
| [`docs/internal/release-checklist.md` section 1][releasechecklist-1] | Every model the user can pick must exist today; where each list is checked |
| `frontend/src/surfaces/Analytics.tsx`, `frontend/src/surfaces/settings/AIProvidersPanel.tsx`, `ModelPicker.tsx` | The old Usage and provider screens |
| [`docs/internal/queueing.md` sections 4][queueing-4] to 8 | The AI lanes and the "How AI work waits" setting |

**Facts to carry.** A command adds its own prompt to every call, and the size of that prompt changes with the command's version and the folder it runs in.

- With its defaults, `claude -p` read 43,106 input tokens for a prompt that OpenRouter counted as 24 ([prototype runs][ev]).
- With the flags of [section 5.1][s5.1], `claude` 2.1.340 read 911 to 947 tokens in an empty folder outside any git repository, and 1,298 and 1,304 inside one. In 8 of 14 runs it also made a side call to Haiku 5.5 of 1,169 tokens ([claude runs][ev2-claude]).

Usage computes this share per command from the command's last Test call, so no number is compiled in ([R3.18][R3.18]).

**Defects never to copy** (Fact):

1. A model picker was keyed on the prompt name, so `networker_draft`, which runs as `draft`, found no route and had no picker anywhere (old app D48). Here routes are keyed on the operation kind only.
2. `apply_runs.usage` said `cost_usd` where `operations.usage` said `usd`, and a silent zero-cost bug followed ([`data-model.md` section 4.1][datamodel-4.1], commit `6c29d83`). Here there's 1 ledger table with 1 column name.
3. An open circuit (a revoked key) showed nowhere on the provider row (old app S-C16, open). Here the row shows it.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r3-1"></a>R3.1 | The core exposes 1 call, `llm::complete`, that returns a reply or a `CoreError`. A request carries the kind, the operation id, the system prompt, the messages and the output limit, and may name a provider and model that replace the route, as Test does | Requirement, [design section 19][brief]. The image moves to step 11, its first caller: Decision taken by the agent |
| <a id="r3-2"></a>R3.2 | 2 HTTP wire formats, Anthropic Messages and OpenAI-style `/chat/completions`, both streamed. No provider SDK, and no client crate beyond `reqwest` ([ADR 0005][adr5]) | Requirement, [design section 19][brief]; the crate, Decision taken by the agent |
| <a id="r3-3"></a>R3.3 | The HTTP presets OpenRouter, Anthropic, OpenAI, Google, xAI, Z.ai, the Z.ai Coding Plan, OpenCode and a model on this computer ship, with the command `claude`. The app runs a command only if its maker documents a way to switch off all its tools. `codex`, `agy` and `grok` have no such way ([section 5.1][s5.1]), so their rows say "Not supported yet" and why, and the app never starts them | Requirement, old app `engine_config.py`. A plan and an API key for each of Anthropic, OpenAI, Google and xAI: Requirement, maintainer, 2026-12-26. A command runs only with its tools off: Requirement, coordinator, 2026-12-26 |
| <a id="r3-4"></a>R3.4 | `claude` runs in a new empty folder that only the user can open. It gets none of the app's environment but the variables that the app names for it. While the app's own environment names an Anthropic key or another address for the calls, no call starts, and the row names the variable. Its tools, settings, hooks and MCP servers are off by its own flags. The prompt goes on standard input, never on the command line or in a file. The app ends the command and every process it started on timeout, on cancel, on quit and when the command ends by itself. They also end when the app is killed or crashes. An error that quotes the request is kept without its words | Requirement, [design section 19][brief], old app F-L9. The flags and standard input, Decision taken by the agent from the [prototype runs][ev]. The quit, the kill, the processes left behind and the quote, coordinator, 2026-12-26 (Linear SRI-63) |
| <a id="r3-5"></a>R3.5 | Every request the app sends to a provider, and every command it starts, writes 1 row to `llm_calls`. The app commits the row in state `sent` before the request leaves. The row takes the provider's generation id when the headers bring it, and turns `ok`, `failed` or `cancelled` when the call ends. At the next start, a row still `sent` turns `interrupted`. The row holds the operation id, kind, provider, model, attempt, tokens in and out, cache tokens, cost and its source, latency and state. A call refused before it is sent writes none | Requirement, [design section 19][brief]. The `sent` row, Decision taken by the agent from the coordinator's ruling on the verdict on the first version of step 3's plan. The refusal, Decision taken by the agent: nothing was sent, so nothing could cost |
| <a id="r3-6"></a>R3.6 | Cost comes from the provider when the reply reports one, such as OpenRouter's `usage.cost`. Else it comes from the price list, by the tier the prompt falls in. Before every call on a plan, the app asks the command who pays, and it refuses the call if nobody is signed in or an API key pays. A plan's call costs $0 of spend. If the plan is used up and the account sells extra usage, the setting "Paid extra usage" decides, and it is off at install. While it is off, the app ends the call as soon as the command says so, and the work waits until the plan resets. Until then no call on that plan starts, also not by a press. Turning the setting off while the plan is used up starts that wait at once. While it is on, the call costs what the command reports, and that counts as spend. A notice on every screen says that each call now costs extra, from the first such call until the plan covers a call again. A local model's call costs $0, and a reply with a status other than 200 $0. A call that ended with no cost, such as a cancel, an error inside the stream or an interrupted call, gets its cost by the provider's lookup where there is one. Else its cost is `unknown`, never guessed. Usage shows an unknown cost as "Not known", counts those calls, and never shows them as $0 | Requirement, [design section 19][brief]; Python price map. The question before each call, and the setting and the notice of paid extra usage, coordinator, 2026-12-26 (Linear SRI-63). The lookup and its times, Decision taken by the agent: OpenRouter billed each killed call, and its lookup answered 7 s to 18 s later ([kill runs][ev-kill]). The $0, from OpenRouter's 402, which left the key's usage unchanged ([key limit][ev2-limit]) |
| <a id="r3-7"></a>R3.7 | Each of the 9 kinds of [section 5.2][s5.2] routes to 1 provider and model, or to off. Routes are keyed on the operation kind. While no kind has a provider, the next one connected gets every kind, each with the model that suits it. The candidate can change each kind, and can give every kind to another provider with 1 click | Requirement, old app D48; `research`, [R7.25][r7-25]. The 1 click, Decision taken by the agent: a move of each kind takes 1 pick per kind |
| <a id="r3-8"></a>R3.8 | A call makes up to 3 attempts on a 429, a 5xx, a 529, a network error, an idle timeout or an empty reply, with full-jitter exponential backoff. A `Retry-After` of 1 s or more holds the provider until then, for 31 days at most. When the candidate pressed something and waits for its answer, the call waits out a hold with 60 s or less left, and fails with the hold's reason for a longer one. Test makes 1 attempt. A refused key and a key with no credit left are never retried. Any other answer is never retried | Requirement, old app `completion_retry.py`. The refused key, the coordinator's ruling of 2026-12-24: the same key gets the same answer. The hold for each `Retry-After`, Decision taken by the agent: 1 rule for every length, and it stands after a restart |
| <a id="r3-9"></a>R3.9 | Per provider, 5 failed calls in a row open a circuit. The ledger is the count, and only a refused key, a 5xx, a 529, an idle timeout or an empty reply counts. The provider then holds for 60 s, and 1 probe goes through. A success closes the hold, and a failure keeps it for double its last wait, up to 1 hour. When all 5 were refused keys, the hold is `auth_failed`, and Casey asks for a new key. Settings shows the pause and the time left on the provider's row | Requirement, old app `circuit.py`, S-C16. The refused key, Decision taken by the agent from the coordinator's ruling: `SetModelsBad` draws "Refused 5 calls in a row" and "Paused 42 s" ([`ui.md` section 4.11][ui-settings]). The doubled wait, Decision taken by the agent: a revoked key would otherwise get 1 call a minute for as long as the candidate is away |
| <a id="r3-10"></a>R3.10 | "Test" on a provider makes 1 real call with a 1-word reply and shows the model that answered, the latency, and the cost, that the plan covers it, or that it was paid extra usage. A key gets this test as soon as it is saved, by "Check key". A row shows the last result of its provider. A provider is refused when a call since the key or the sign-in came ended in `auth_failed` or `cli_started_on_key`, and no call worked after that one. A refused provider never counts as ready, its row says who refused it, and the field for a new key is open on that row. A test that failed for another reason counts until a call works after it, in real work too. While a plan is known to be used up, and "Paid extra usage" is off, "Test" starts no call, and the row says when the plan resets | Requirement, Python verify. The check on save, the refused state and the last result, coordinator, 2026-12-26 (Linear SRI-79) |
| <a id="r3-11"></a>R3.11 | A model menu offers only models the provider serves today: OpenRouter's live list, and the compiled list for the rest. The price list and the compiled model list carry the date they were last checked and their source, and the release workflow fails when that date is more than 30 days old | Requirement, old app [`release-checklist.md` section 1][releasechecklist-1] |
| <a id="r3-12"></a>R3.12 | API keys live in the keychain through `secrets::set`, and the database holds only the hint that Settings shows: the provider's public prefix, "…" and the last 4 characters. The app computes the hint once, at connect, and keeps it in the provider's row. The app reads the keychain only for Test and for a model call, because macOS can ask the user at each read. A key that would keep fewer than 16 characters hidden shows no characters, so a key under 20 characters shows none | Requirement, [design section 19][brief]. The hint, Decision taken by the agent from the coordinator's ruling on the verdict on the first version of step 3's plan and the canvas's `sk-ant-…4f2a` |
| <a id="r3-13"></a>R3.13 | The AI lanes: `ai_requests`, cap 4, for any model kind the candidate or Casey asked for. `ai_writing`, cap 4, for `tailor`, `cover`, `research` and `draft` that the app asked for. `scoring` for `score` that the app or a schedule asked for, with the cap "Calls at once": 1, 2, 4, 8, 20 or no limit, default 4. The first call of a run that pays for each call goes alone ([step 6 section 5.5.1][l-price-of-a-press]). A plan runs 4 calls at once at most, for all lanes together, and the next call waits for the end of 1. While a plan scores the jobs, "Calls at once" offers 1, 2 and 4, and `scoring` starts no more than 4 runs. Of the jobs that the app scores by itself, it starts no more than 3 on a plan, so 1 turn stays free for a call that the candidate waits for ([R6.27][l-r6-27]). Step 11 adds `extract`, cap 1, with its kind | Requirement, old app D50, D51, [`queueing.md` section 5][queueing-5]; no "1 queue" choice, Decision taken by the agent: the canvas draws only "Calls at once". The limit of a plan, coordinator, 2026-12-26: each call is a process of its own. The free turn, Decision taken by the agent, 2027-01-02, from [R3.14][R3.14] |
| <a id="r3-14"></a>R3.14 | A request the candidate or Casey makes never waits behind the app's own AI work | Requirement, [`queueing.md` section 3][queueing-3] |
| <a id="r3-15"></a>R3.15 | A call's response is capped at 20 MB; a larger one fails with `reply_too_large`. The error output of `claude` is capped at 1 MB. Past it the app ends the command, and the call fails with the same code | Requirement, old app `engines_http.py`. The error output, coordinator, 2026-12-26 |
| <a id="r3-16"></a>R3.16 | Requests carry the user agent `findsyoujobs/<version>` and nothing that identifies the user beyond what the provider needs | Constraint, [`VALUES.md` item 7][values-items] |
| <a id="r3-17"></a>R3.17 | When a provider can't serve, only the work routed to it waits. Its runs turn `waiting` on 1 hold, make no call and hold no lane slot. A hold that needs the candidate posts 1 Casey message, and a hold that ends at a known time shows on the provider's row and clears then. The app never moves work to another provider by itself. When the candidate fixes the cause or routes the kind elsewhere, the waiting runs go on from their own saved work. A scoring run ends instead if the work goes to another provider or model, because its price changes ([R6.26][l-r6-26]). A plan's cap shows the time it resets | Requirement, [design section 10.3][s10.3] and [section 9.1][s9.1]; the canvas's Providers line, [`ui.md` section 4.11][ui-settings] |
| <a id="r3-18"></a>R3.18 | Every cost on screen says where it came from: "Reported by" the provider, "The app's price list, checked" with its date, "On your plan", "Paid extra usage, beyond your plan", "On this computer" or "Not known". A call that the plan covers adds no dollars to spend. "What your plans covered" shows their count, an estimate at list prices, the command's own share of the tokens, and the plan's use and reset time when the command reports them | Requirement, [design section 10.3][s10.3]; the labels, [`ui.md` section 4.9][ui-usage] |
| <a id="r3-19"></a>R3.19 | Settings, AI models shows each kind of work as 2 menus: the provider, then that provider's models. With 1 provider set up, the provider menu is shown and turned off. With no provider, the model menu reads "No model" and the work is off | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r3-20"></a>R3.20 | Spend limits: 1 for a month and 1 for a day, $25 and $3 at install, each one cleared to turn it off. They count dollars reported by a provider or priced by the list, in the local calendar month and day. At a limit, the app refuses a paid call before it is sent for any run the candidate did not start, and the run waits on the limit until the period ends. Runs the candidate started, Casey's own chat turns, and plan and local calls go on. If the last call on a plan was paid extra usage, the limits count the plan as a paid provider. "Tell me at 80% of a limit" sends 1 Casey message and 1 OS notification, once per limit per month | Decision, maintainer, [design section 19.8][d19.8]. A month and a day, the defaults and once a month, Decision taken by the agent from [`ui.md` section 4.9][ui-usage]. Runs that Casey queues wait, Decision taken by the agent: 1 Casey turn can queue hundreds of paid calls |
| <a id="r3-21"></a>R3.21 | The app sorts a provider's reply into an error code by what its body says, by the tables of [section 5.4][s5.4], and a status alone never decides it. Only an invalid or revoked key is `auth_failed`. A key past its own budget is `key_limit`, and it holds the provider. A moderation flag, a guardrail block or a refusal is `refused_content`: that 1 call fails with the provider's reason, holds nothing and is never retried. An error inside a 200 stream has its own rows. A reply that no row names fails the call as `unknown_reply`, with its status and body | Decision taken by the agent from the coordinator's ruling on the verdict on the first version of step 3's plan. The tables, from 9 recorded replies and 5 providers' error pages ([second pass][ev2]) |

## 5. Design

### 5.1 The module

```rust
// crates/core/src/llm/mod.rs
pub struct Request {
    pub kind: Kind,
    pub operation_id: OperationId,
    pub system: String,
    pub messages: Vec<Message>,
    pub max_tokens: u32,
    pub target: Option<Target>,
}
pub struct Reply { pub text: String, pub model: String, pub usage: Usage }
pub enum Engine { Http(Address), Command(Installed) }

pub async fn complete(ctx: &OpCtx, req: Request) -> Result<Reply, CoreError>;
```

- `complete` takes the request's target or the kind's route, waits on any open hold of that provider, checks the spend limit, and runs the engine with retries. Before each attempt leaves, it commits the attempt's ledger row in state `sent`, and it settles that row when the attempt ends. It's the only function that spends money on a model.
- 1 `match` on `Engine` in `run`. No trait: 1 job with 2 wire formats and 1 command.
- HTTP goes through 1 shared `reqwest::Client` with `rustls` and its `ring` provider, built once. Every call streams. OpenAI's format sets `stream_options.include_usage`. Anthropic's format sends `x-api-key` and `anthropic-version`, and the rest send a bearer token.
- Cancel is a `select!` on the run's `CancellationToken` against the request and each chunk. Dropping the stream closes the connection.
- Every wait is bounded by `Clock::within` with a named deadline, which counts only time awake:

| Deadline | Length | Why |
|---|---|---|
| `LLM_FIRST_BYTE` | 300 s | OpenAI's API sends no byte while a model reasons |
| `LLM_IDLE` | 60 s between chunks | OpenRouter sends a comment line and Anthropic a `ping` while a model works |
| `CLI_CALL` | 600 s for a whole command | The old app's default |
| `CLI_STATUS` | 30 s for a free command, such as the sign-in state | The candidate's own shell runs all of its start files before it names the `PATH` |
| `CLI_END` | 5 s for a quit to wait until its commands ended | macOS held a new 250 MB program for 2.6 to 4.6 s before a kill reached it |

- [`tools.rs`](../../crates/core/src/llm/tools.rs) runs `claude` through `process-wrap`, in a new session on Unix or a job object on Windows. It starts in a new empty folder that only the user can open, and its standard input closes after the prompt.
- Every process that the command started ends with it. That holds if the app stops the command, if the command ends by itself, if the app quits, and if the app is killed or crashes. A quit closes the store first, so the next start finds the operation `running` and recovers it. The quit then waits at most `CLI_END` until the commands ended and the app tried to remove their folders. What still runs after that keeps its folder and its file in `<data>/tools/` for the next start. A process that opens a session of its own escapes this.
- On macOS 1 kill is not enough. `SIGKILL` has no effect on a process that is in the middle of an `exec`, and macOS takes seconds for the `exec` of a program that is new to it. A process that is just being born can miss the kill too. So [`group.rs`](../../crates/core/src/llm/group.rs) asks the system to tell it when a process of the group ends or begins another program (`EVFILT_PROC` of `kqueue`). After each such event it kills the group again, until `ps` lists no process of the group that runs (Linear SRI-101).
- The app removes the command's folder only after the command ended, because Windows removes no folder that a process still runs in. 1 task per command waits for that end and then removes the folder. It waits for every process of the job on Windows, and for every process of the group on macOS. On Linux it waits for the command itself, because 1 `SIGKILL` reaches the whole group there. The task goes on after a timeout, a cancel or a quit drops the call (Linear SRI-100). The call does not wait for the task, so nothing that happens while the command ends can lose an answer that is paid for. On Windows an empty folder can stay with its file until the next start. Windows counts a process out of the job up to 28 ms before it frees the folder that the process ran in, and it has no event for that moment that the app can wait on without `unsafe` code. That happened to 81 of 1,600 folders on a busy machine and to 0 of 800 on a quiet one ([run 52932831883](https://github.com/findsyoujobs/findsyoujobs-desktop/actions/runs/52932831883)). The prompt in the folder is gone by then.
- A killed app runs no code of its own, so the operating system tells the command's group about it:

| System | What ends the command after a kill of the app |
|---|---|
| macOS, Linux | The command's standard error is a socket, and only the app holds its other end. A small `/bin/sh` in the command's process group waits on that socket. When the app ends, the system closes the app's end, the wait ends, and the shell sends `SIGKILL` to the group |
| Windows | The job object has the limit `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`. Only the app holds a handle to the job, and Windows ends every process of a job when its last handle closes ([job objects][s-job]) |

- Linux can also send a signal when a parent ends, by `PR_SET_PDEATHSIG`. The app does not use it, because it reaches the command and none of its children, and because it fires when the thread that started the command ends ([manual page][s-pdeathsig]).
- If the shell itself was killed too, the next start ends the command. [`left.rs`](../../crates/core/src/llm/left.rs) keeps 1 file in `<data>/tools/` for each command. The app writes the file before it makes the command's folder, so no kill of the app can leave a prompt that no file leads to. Once the command runs, the file holds its process number and the time it started. The app writes the whole file under another name first and then renames it.
- The system gives the number of an ended process to a new one. So the next start ends a process only if its number and its start time both match the file, and it never goes by a name. The process can end by itself between that check and the kill. The kill then finds no process, and the app goes on to remove the folder. On Windows the file names no process, because Windows ends the command with the app.
- The next start then removes the folder. The folder is `findsyoujobs-` plus the file's own name, directly in the system's temp folder, so nothing that is written in a file can lead to another folder. The app reports a link or a file in the place of that folder and leaves it alone. It reports a file that it can't read, and removes it with its folder. If a folder can't be removed, its file stays, and the next start tries again.
- [`cli.rs`](../../crates/core/src/llm/cli.rs) writes the command and reads its answer:

| Part | What it is |
|---|---|
| Arguments | `-p --model <m> --output-format stream-json --verbose --system-prompt-file system.md --tools "" --strict-mcp-config --no-chrome --setting-sources "" --disable-slash-commands --max-turns 1 --no-session-persistence` |
| Standard input | The prompt. A talk of many turns names who said what |
| The reply | The `result` event's text, `is_error` and `usage`, and the tokens of every model in its `modelUsage`. The model is the one that the `assistant` event names. If none is named, the call fails with `unknown_reply` |
| Its tools | Off, by `--tools ""`. `claude --help` says: "Built-in tools to make available: "" for none" |
| The candidate's own Chrome | Out of reach, by `--no-chrome`. `claude --help` says: "Turn off Claude in Chrome" |
| Who pays | The `init` event's `apiKeySource`. Any value but `none` ends the call with `cli_started_on_key` |
| Paid extra usage | The `rate_limit_event`'s `isUsingOverage`, `overageInUse` or a `rateLimitType` of `overage`, or a `status` of `rejected` while `overageStatus` allows more. `claude` says this only inside a call, and no command or flag of its help tells it before. So each call that is with `claude` at that moment, 4 at most, can cost a part before the app ends it. `resetsAt` is the plan's reset time, except with the type `overage`. That time can be the reset of the extra usage itself, so the app then counts the plan's reset time as unknown |
| The network is lost | A `system` event of subtype `api_retry` with `error_status` null, after 0.45 s. The app ends the command, and the attempt fails with `network` |

- The arguments and the network event were measured on `claude` 2.1.340 ([prototype runs][ev], [network runs][ev2-net]). A recorded `rate_limit_event` holds `isUsingOverage` and `overageStatus` ([events][ev-claude-events]). `overageInUse` and `apiKeySource` come from the types of Anthropic's `@anthropic-ai/claude-agent-sdk`. No real call has shown them, and none has been paid as extra usage.
- The app finds the command on the `PATH` that the candidate's login shell names, because an app that the Finder starts gets a shorter one. A file that can't run does not count. If the app was started with no `SHELL` variable, or with no `PATH` on Windows, the check fails and names the variable. The command gets that `PATH` and the variables that `PASSED_ON` in [`tools.rs`](../../crates/core/src/llm/tools.rs) lists, and no others: the candidate's home folder, language, plan sign-in and proxy.
- `OVERRIDES` in the same file lists the 3 variables that name an Anthropic key or another address for the calls. If the app's environment holds one, the sign-in check answers `overridden` with its name and starts nothing, and a call ends with `cli_overridden`. The app does not drop the variable in silence, because the candidate set it.
- Before every call, `claude auth status --json` says who pays. The app looks at the holds and the spend limits first, so a job that waits for one of them starts no check. The app goes on only if `loggedIn` is true and `authMethod` is `claude.ai` or `oauth_token`. Every other method bills a key.

**Why the app does not run `codex`, `agy` and `grok`.** A prompt carries job postings that anyone can write, and a posting can ask a tool to run a command. In headless mode, `codex --sandbox read-only` and `agy --sandbox` each ran a shell command outside their folder when the prompt asked ([tool run][ev2-tools]). An app that waits for such a tool to announce an act and then ends it can come too late. So the maker must document a way to switch off every tool:

| Command | What its maker documents |
|---|---|
| `codex` 0.175.0 | `--disable` switches off a named feature, such as `shell_tool`. No feature or setting names the file editor, which the source adds by the kind of model ([source][s-codex]) |
| `agy` 1.6.4 | Deny rules for 7 named kinds of action, and none for every tool ([permissions][s-agy]) |
| `grok`, not installed on this Mac | `--tools` leaves "always-on MCP meta-tools" on ([guide][s-grok]) |

A candidate with one of these plans uses an API key of the same company. A command gets its row back when its maker documents the switch and a live run proves it.

### 5.2 Providers, models and prices

[`crates/core/src/llm/providers.rs`](../../crates/core/src/llm/providers.rs) holds 1 row per preset with its engine, base URL, key prefix, default model and compiled model list. It is a Rust table, so the compiler checks each row and the app parses no file (Decision taken by the agent):

| Preset | Row in Settings | Format | Base URL | Key prefix | Cost from |
|---|---|---|---|---|---|
| `openrouter` | OpenRouter | OpenAI chat | `https://openrouter.ai/api/v1` | `sk-or-v1-` | The provider, and a lookup for a call with no cost |
| `anthropic` | An Anthropic API key | Messages | `https://api.anthropic.com` | `sk-ant-` | The price list |
| `openai` | An OpenAI API key | OpenAI chat | `https://api.openai.com/v1` | `sk-` | The price list |
| `google` | A Google API key | OpenAI chat | `https://generativelanguage.googleapis.com/v1beta/openai` | None | The price list |
| `xai` | An xAI API key | OpenAI chat | `https://api.x.ai/v1` | `xai-` | The price list |
| `zai` | Z.ai | OpenAI chat | `https://api.z.ai/api/paas/v4` | None | The price list |
| `zai-coding` | Z.ai Coding Plan | Messages | `https://api.z.ai/api/anthropic` | None | The plan |
| `opencode` | OpenCode | OpenAI chat | `https://opencode.ai/inference/openai/v1` | `sk-` | The provider, else the price list |
| `local` | A model on this computer | OpenAI chat | The address the user gives | None | This computer |
| `claude` | Claude Code | `claude` | None | None | The plan, or the command for paid extra usage |
| `codex` | Codex on your ChatGPT plan | None. The app does not run it | None | None | None |
| `agy` | Gemini | None. The app does not run it | None | None | None |
| `grok` | Grok | None. The app does not run it | None | None | None |

The user can give any preset an address of their own, such as a proxy. A new address needs the key again, so the app never sends a saved key to an address the user did not pair it with. At an address of the user's own, the model list is the live one, and the app's price list does not apply.

The key hint of [R3.12][R3.12] is the preset's prefix when the key starts with it, then "…", then the key's last 4 characters. It shows only when at least 16 characters stay hidden, and otherwise the row reads "In your Keychain." with no characters of the key:

| Key | Hint |
|---|---|
| 10 characters | None |
| 19 characters, no known prefix | None |
| 20 characters, no known prefix | "…" and the last 4 |
| 49 characters with no known prefix, the shape of a Z.ai key | "…" and the last 4 |
| `sk-or-v1-` and 12 more characters, so 8 stay hidden | None |
| `sk-ant-api03-` and 95 more characters | `sk-ant-…` and the last 4 |

The models of a provider that gets work:

- A kind of work gets the provider's default model. `claude` and `anthropic` have 2: Sonnet 5.6 for `tailor`, `cover`, `apply` and `chat`, and Haiku 5.5 for the rest. The screen of the canvas shows that split. Every other provider has 1 default (Decision taken by the agent).
- The app does not know the models of `local`. Its kinds of work have no model until the first test that works. The model that answered that test then gets them.

The 9 route kinds and the Settings row of each:

| Kind | Row | Step that calls it |
|---|---|---|
| `score` | Scoring jobs | 6 |
| `tailor` | Tailoring resumes | 7 |
| `cover` | Cover letters | 7 |
| `research` | Company briefs | 7 |
| `extract` | Reading your resume | 4 and 11 |
| `draft` | Referral messages | 8 |
| `apply` | Filling applications | 11 and 12 |
| `chat` | Casey | 13 |
| `mail` | Sorting unclear mail | 10 |

`llm_test` is the kind of Test, and its request names its provider and model. Its output limit is 1,024 tokens, because a model that reasons spends tokens before its first word. On 1 line of JSON, [GPT-6 Luna][ev-luna] spent 38 and [GLM-5.3 Flash][ev-glm] spent 152. A limit of 8 would fail a key that works with `reply_cut`.

[`crates/core/src/llm/prices.rs`](../../crates/core/src/llm/prices.rs) holds, per provider and model, US dollars per token for input, output, cache read and cache write, with tiers by prompt tokens, a `checked` date and a source. The shape follows OpenRouter's model list, which writes a tier as an entry of `overrides` with `min_prompt_tokens`. P3.3 checks every row against each provider's live list and pricing page on its own day. OpenRouter's menu reads `GET /api/v1/models`, which needs no key.

The same list gives the most that a call can cost before it leaves (`at_most`): the bytes of the prompt and 64 more, each at the dearer rate of input and cache write, and `max_tokens` at the output rate. No token is shorter than 1 byte, so the prompt never has more tokens than bytes. An OpenRouter model takes the row of its maker, such as Anthropic's `claude-haiku-5-5` for `anthropic/claude-haiku-5.5`. [OpenRouter's own list on 2026-12-23][ev-or-list] has the same price for Haiku 5.5 and GPT-6 Luna, and half of it for GLM-5.3 Flash. The row counts at the user's own address too. The most is only as good as the list: if a provider charges more than its listed price, the calls that run at that moment can go past the price. The next call of the run counts as much as the dearest one before it. [Scoring][l-r6-26] is the only work that holds its runs to it.

### 5.3 The migrations

Step 13 creates `chats` and `chat_messages` ([spec 13 section 5.2][s13-5.2]). The rest is in 2 parts. [`0008_llm.sql`](../../crates/store/migrations/0008_llm.sql) shipped first, with `llm_providers`, `llm_routes`, `llm_calls` and the lanes of `llm_test`. The migration that adds the holds, the limits and the retry and lookup columns follows, under the next free number. The SQL below is the state after both.

```sql
CREATE TABLE llm_providers (
  provider   TEXT PRIMARY KEY,           -- a row of providers.rs
  base_url   TEXT,                       -- NULL for the preset's own; the key is in the keychain under llm/<provider>
  has_key    INTEGER NOT NULL CHECK (has_key IN (0,1)),
  key_hint   TEXT CHECK (key_hint IS NULL OR has_key = 1),  -- what Settings shows of the key, computed at connect
  test_id    TEXT,                       -- the operation of the last Test, NULL after each connect
  added_at   INTEGER NOT NULL
);

CREATE TABLE llm_routes (
  kind     TEXT PRIMARY KEY CHECK (kind IN ('score','tailor','cover','research','extract','draft','apply','chat')),
  provider TEXT REFERENCES llm_providers(provider) ON DELETE SET NULL,  -- NULL means off
  model    TEXT
);

CREATE TABLE llm_holds (
  id         TEXT PRIMARY KEY,
  provider   TEXT,                       -- NULL for 'no_model' and 'spend_limit'
  reason     TEXT NOT NULL CHECK (reason IN ('auth_failed','key_limit','credits_out','quota_exceeded','extra_usage_off','rate_limited','paused',
               'network','model_unavailable','cli_missing','cli_signed_out','no_model','spend_limit')),
  detail     TEXT NOT NULL,              -- the provider's code and message, cut at 200 characters
  until_at   INTEGER,                    -- the wall time it ends by itself, or NULL
  chat_id    TEXT REFERENCES chats(id),  -- the Casey thread, when it needs the candidate
  created_at INTEGER NOT NULL,
  cleared_at INTEGER
);
CREATE INDEX ix_llm_holds_open ON llm_holds (provider) WHERE cleared_at IS NULL;

ALTER TABLE operations ADD COLUMN hold_id TEXT REFERENCES llm_holds(id);
CREATE INDEX ix_operations_hold ON operations (hold_id);

CREATE TABLE llm_calls (
  id                 TEXT PRIMARY KEY,
  operation_id       TEXT,               -- no FK: the ledger outlives pruned operations
  kind               TEXT NOT NULL,
  provider           TEXT NOT NULL,
  model              TEXT NOT NULL,
  attempt            INTEGER NOT NULL CHECK (attempt BETWEEN 1 AND 3),
  provider_ref       TEXT,               -- OpenRouter's generation id or the provider's request id, saved when it arrives
  tokens_in          INTEGER,
  tokens_out         INTEGER,
  tokens_cache_read  INTEGER,
  tokens_cache_write INTEGER,
  cost_usd           REAL,               -- NULL: sent, pending or unknown
  cost_source        TEXT CHECK (cost_source IN ('provider','price_list','plan','extra_usage','local','unknown','pending')),
  cost_due_at        INTEGER,            -- the next lookup, only while pending
  cost_lookups       INTEGER NOT NULL DEFAULT 0,
  pays_extra         INTEGER NOT NULL DEFAULT 0 CHECK (pays_extra IN (0,1)),  -- the plan does not cover it, kept while it runs
  plan_resets_at     INTEGER,            -- when that plan resets, if the provider said it
  retry_at           INTEGER,            -- when the next attempt starts, for an attempt that retries
  plan_report        TEXT,               -- the command's report of plan use, read back whole
  latency_ms         INTEGER,            -- NULL while sent, and for an interrupted call
  state              TEXT NOT NULL CHECK (state IN ('sent','ok','failed','cancelled','interrupted')),
  error_code         TEXT,
  created_at         INTEGER NOT NULL,
  CHECK ((state = 'sent') = (cost_source IS NULL))
);
CREATE INDEX ix_llm_calls_created ON llm_calls (created_at);
CREATE INDEX ix_llm_calls_operation ON llm_calls (operation_id);
CREATE INDEX ix_llm_calls_provider_created ON llm_calls (provider, created_at);
CREATE INDEX ix_llm_calls_kind_created ON llm_calls (kind, created_at);
CREATE INDEX ix_llm_calls_model_created ON llm_calls (model, created_at);
CREATE INDEX ix_llm_calls_pending ON llm_calls (cost_due_at) WHERE cost_source = 'pending';
CREATE INDEX ix_llm_calls_sent ON llm_calls (created_at) WHERE state = 'sent';

ALTER TABLE settings ADD COLUMN scoring_cap INTEGER DEFAULT 4;            -- NULL means no limit
ALTER TABLE settings ADD COLUMN spend_limit_month_usd REAL DEFAULT 25;    -- NULL means no limit
ALTER TABLE settings ADD COLUMN spend_limit_day_usd REAL DEFAULT 3;       -- NULL means no limit
ALTER TABLE settings ADD COLUMN extra_usage_allowed INTEGER NOT NULL DEFAULT 0 CHECK (extra_usage_allowed IN (0,1));
ALTER TABLE settings ADD COLUMN limit_notice INTEGER NOT NULL DEFAULT 1 CHECK (limit_notice IN (0,1));
```

`crates/store` builds a `DueAt` from `llm_calls.retry_at`, `llm_calls.cost_due_at` and `llm_holds.until_at`, beside step 2's sources.

A ledger row moves through these states, and only these:

| From | To | When |
|---|---|---|
| None | `sent` | `complete` commits the row in its own transaction, and only then sends the request or starts the command. If the plan does not cover the call, `complete` writes no row |
| `sent` | `sent` | The headers bring a generation id, and the row saves it in `provider_ref` at once |
| `sent` | `ok`, `failed` or `cancelled` | The attempt ends. The same transaction writes the tokens, the cost or `pending`, the latency and the error code |
| `sent` | `interrupted` | The next start, in step 2's `recover`, before the dispatch loop runs. The row's cost turns `pending` if it has a generation id on a provider with a lookup, `plan` at $0 for a command on a plan, `local` at $0 for a model on this computer, and `unknown` for the rest |

A kill before the commit leaves no row and sends nothing. A kill after it leaves 1 `sent` row, which the next start settles.

This adds 1 case to step 2's table "What survives a kill", with no edit to spec 02: a model call in flight becomes 1 `interrupted` ledger row, and its run follows step 2's rule for an interrupted run.

`llm_calls` is never pruned by maintenance: at about 200 bytes a row, 1 million calls is about 200 MB, and the ledger is the user's spend history (Decision taken by the agent). Row D125 of [`spec.md`][spec] covers pruning, due when any install's ledger passes 1 million rows.

### 5.4 Retries, holds and the circuit

- Backoff: attempt k waits a uniform draw from 0 to the smaller of 30 s and 2 s times 2 to the power k, from `fastrand`. The attempt's ledger row records `retry_at`, and the run waits on `Clock::until` for it, in a `select!` with its cancel token.
- A call that ended with no cost and has a generation id on OpenRouter turns `pending`. Its lookup reads `GET /api/v1/generation` at recorded times 10 s, 30 s, 70 s, 150 s, 310 s and 630 s after the call ended, or after the start that settled an interrupted call, so each gap doubles. Each 404 moves `cost_due_at` to the next time, and after the sixth the row turns `unknown`. After 3 kills the lookup answered 404 for 7.0 s, 12.9 s and 12.9 s, and after a cancel for about 18 s ([kill runs][ev-kill], [prototype runs][ev]). A call with no generation id, such as one killed before the headers came, and a call on a provider with no lookup turn `unknown` at once.

The app sorts each reply by the first row that matches it, in the order of these tables. "Measured" means the lab recorded that reply, and "Docs" means the provider's error page says so, read on 2026-12-23. A fixture of a docs row replays the docs' example and names that page.

**A reply with a status other than 200.**

| Provider | Status | What the body says | Code | Source |
|---|---|---|---|---|
| OpenRouter | 401 | `{"error":{"code":401,"message":"User not found."}}`, or `authentication_error` on `/messages` | `auth_failed` | Measured ([replies][ev2-errors]), and Docs: "disabled/invalid API key" ([statuses][d-or-l]) |
| OpenRouter | 402 or 403 | `metadata.limit_source` is `openrouter_key_limit`, `openrouter_guardrail_budget` or `openrouter_workspace_budget` | `key_limit` | Measured as 402 ([key limit][ev2-limit]), Docs as 403 ([budgets][d-or-b]) |
| OpenRouter | 402 | `metadata.limit_source` is `openrouter_in_flight_budget` | `rate_limited` | Docs ([budgets][d-or-b]) |
| OpenRouter | 402 | No `limit_source` | `credits_out` | Docs ([statuses][d-or-l]) |
| OpenRouter | 403 | `metadata.reasons` with `flagged_input`, "Request blocked", or `error_type` `content_policy_violation` or `refusal` | `refused_content` | Docs ([moderation][d-or-m], [content policy][d-or-c]) |
| Anthropic | 401 | `authentication_error`, for a malformed, revoked or expired key | `auth_failed` | Measured ([replies][ev2-errors]) |
| Anthropic | 402 | `billing_error` | `credits_out` | Docs ([402 and 403][d-an-4]) |
| Anthropic | 429 | `rate_limit_error` with `details.error_code` `enforced_spend_limit_reached`, the monthly spend cap | `key_limit` | Docs ([spend-cap code][d-an-c]) |
| Anthropic | 403 | `permission_error` | `bad_request` | Docs ([402 and 403][d-an-4]) |
| OpenAI | 401 | `invalid_api_key` | `auth_failed` | Measured ([replies][ev2-errors]) |
| OpenAI | 429 | `error.code` `api_key_spend_limit_exceeded`, `project_spend_limit_exceeded` or `organization_spend_limit_exceeded` | `key_limit` | Docs ([429 codes][d-oa-4], [more 429 codes][d-oa-5]) |
| OpenAI | 429 | `error.code` `credit_balance_exhausted` | `credits_out` | Docs ([429 codes][d-oa-4]) |
| OpenAI | 429 | `error.code` `organization_usage_limit_exceeded`, a limit that OpenAI sets | `quota_exceeded` | Docs ([more 429 codes][d-oa-5]) |
| OpenAI | 429 | `error.type` `insufficient_quota` with a code no row above names | `unknown_reply` | Docs: the type covers every billing cause, and only the code names one ([more 429 codes][d-oa-5]) |
| OpenAI | 404 | `error.code` `model_not_found` | `model_unavailable` | Docs ([429 codes][d-oa-4]) |
| Z.ai, both presets | 401 | Code 1000, 1001 or 1003 | `auth_failed` | Measured for 1000 ([replies][ev2-errors]), Docs for the rest ([codes][d-za]) |
| Z.ai, both presets | Any | Code 1113, 1309 or 1314: no balance, or a package that expired | `credits_out` | Docs ([codes][d-za], [to 1315][d-za-2]) |
| Z.ai, both presets | Any | Code 1308, 1310, 1313, or 1316 to 1321 | `quota_exceeded` | Docs ([to 1315][d-za-2], [every row][d-rows]) |
| Z.ai, both presets | Any | Code 1302 | `rate_limited` | Docs ([to 1302][d-za-1]) |
| Z.ai, both presets | Any | Code 1301 | `refused_content` | Docs ([to 1302][d-za-1]) |
| Z.ai, both presets | Any | Code 1210, 1212 to 1215, 1220 to 1222, or 1261 | `bad_request` | Docs ([to 1302][d-za-1]) |
| Z.ai, both presets | Any | Code 1211 or 1311 | `model_unavailable` | Docs ([to 1315][d-za-2], [every row][d-rows]) |
| Z.ai, both presets | Any | Code 1200, 1230, 1234 or 1305 | `provider_error` | Docs ([to 1302][d-za-1], [every row][d-rows]) |
| Z.ai, both presets | Any | Any other code, such as 1005 for two-factor sign-in or 1315 for an enterprise key | `unknown_reply` | Docs ([every row][d-rows]) |
| OpenCode | 401 | `authentication_error`, "Invalid credential" | `auth_failed` | Measured ([replies][ev2-errors]). Its docs publish no other code ([OpenCode][d-oc]) |
| Any | 400 or 404 | The model is not one the provider serves, such as OpenRouter's "is not a valid model ID" | `model_unavailable` | Measured on OpenRouter ([prototype runs][ev]) |
| Any | 429 | Any other body | `rate_limited` | The old app |
| Any | 5xx or 529 | Any body | `provider_error` | The old app |
| Any | 400 | Any other body, such as Anthropic's organization or workspace spend limit that the user set, or OpenAI's policy block, which name no code | `bad_request` | Docs ([errors][d-an-e], [every row][d-rows]) |
| Any | Any other status, 401, 402 and 403 included | A body that no row above names | `unknown_reply` | The coordinator's ruling on the verdict on the first version of step 3's plan |

**An error inside a 200 stream.** The row turns `failed` with the code, and keeps the last usage the stream reported. Its cost comes from OpenRouter's lookup, else from the price list when the stream's final usage came, as it does in Anthropic's `message_delta`, else it is `unknown`.

| Provider | What the stream says | Code | Source |
|---|---|---|---|
| OpenRouter, `/chat/completions` | A chunk with an `error` at the top level or on the choice beside partial content, and `finish_reason` "error". Its `error_type` decides: `content_policy_violation` or `refusal` is `refused_content`, `rate_limit_exceeded` is `rate_limited`, `provider_overloaded`, `provider_unavailable` or `server` is `provider_error`, and `timeout` is `timeout` | By its `error_type`, and `unknown_reply` for any other | Docs ([mid-stream][d-or-s]) |
| OpenRouter, `/messages` | `event: error`, with `error.error_type` sorted as in the row above | By its `error_type` | Docs ([mid-stream][d-or-s]) |
| Anthropic | `event: error` with `overloaded_error` or `api_error` | `provider_error`, and `unknown_reply` for any other type | Docs ([stream error][d-an-s]) |
| Anthropic | `message_delta` with `stop_reason` "refusal". It bills the input and the output so far | `refused_content` | Docs ([refusals][d-an-r]) |
| Z.ai | `finish_reason` "sensitive" | `refused_content` | Docs ([finish reasons][d-za-c]) |
| Z.ai | `finish_reason` "network_error" | `provider_error` | Docs ([finish reasons][d-za-c]) |
| Any | `finish_reason` "content_filter", or a `refusal` in a `delta` that is not empty | `refused_content` | Docs ([OpenAI's finish reasons][d-oa-f], [OpenRouter's refusals][d-or-r]) |
| Any | `finish_reason` "length" or "model_context_window_exceeded", or `stop_reason` "max_tokens" | `reply_cut` | Docs ([finish reasons][d-za-c]), and each format's own field |
| Any | The connection closes before `[DONE]` or `message_stop`, with no error | `network` | The old app |
| Any | `[DONE]` or `message_stop` with no text | `empty_reply` | The old app |

**A command.**

| Command | What it does | Code | Source |
|---|---|---|---|
| `codex`, `agy`, `grok` | Nothing. The app never starts it ([section 5.1][s5.1]) | `cli_unsupported` | Coordinator, 2026-12-26 |
| `claude` | It is not on the `PATH` | `cli_missing` | The old app |
| `claude` | Its status command says that nobody is signed in, before the call starts | `cli_signed_out` | The old app |
| `claude` | Its status command says that an API key pays, before the call starts | `cli_pays_per_call` | Coordinator, 2026-12-26 |
| `claude` | Its `init` event names the place of an API key, after the check said that a plan pays | `cli_started_on_key`. The cost is `unknown`, because the key may pay for a part | Coordinator, 2026-12-26 |
| `claude` | The app's environment holds a variable of `OVERRIDES` | `cli_overridden` | Coordinator, 2026-12-26 |
| `claude` | It reports the network lost, by the events of [section 5.1][s5.1] | `network` | Measured ([network runs][ev2-net]) |
| `claude` | `rate_limit_event` with status `rejected`, and the account pays for no extra usage | `quota_exceeded`, until its `resetsAt` | Measured with status `allowed`, the value a call under its cap gets ([events][ev-claude-events]) |
| `claude` | A sign of paid extra usage from [section 5.1][s5.1], while "Paid extra usage" is off | `extra_usage_off`, until the plan's `resetsAt`. The cost is `extra_usage` with no amount, because the account may pay for a part | Coordinator, 2026-12-26 |
| `claude` | An `assistant` event with an `error` that Anthropic's agent SDK names | By its name: `code_of` in [`cli.rs`](../../crates/core/src/llm/cli.rs) | The SDK's types |
| `claude` | Its `result` is an error with the server's status in `api_error_status` | The code of that status. A number in its words is no status | Coordinator, 2026-12-26 |
| `claude` | Any other failure | `unknown_reply` | The coordinator's ruling on the verdict on the first version of step 3's plan |

**What each code leads to.**

| Code | Retried | Counts toward the circuit | Then |
|---|---|---|---|
| `auth_failed` | No | Yes | The run fails. After 5 in a row, an `auth_failed` hold, and Casey asks for a new key |
| `key_limit` | No | No | A hold, and Casey says the key's own limit at the provider is used up, with the provider's words. The hold ends at the reply's reset time when it gives one, such as OpenRouter's `metadata.resets_at`, and else when the candidate acts ([budgets][d-or-b]) |
| `credits_out` | No | No | A hold, and Casey says the credits ran out |
| `refused_content` | No | No | The call fails with the provider's reason. Nothing holds |
| `quota_exceeded` | No | No | A hold until its reset time. With no reset time, Casey asks |
| `extra_usage_off` | No | No | A hold until the plan's reset time. It also stops "Test", "Try again" and every other press, because each try can cost a part. With no reset time, it stops everything but "Test" and "Try again", so the candidate can find out that the plan reset. Turning "Paid extra usage" on ends the hold. If the candidate turns it on while a call runs, that call opens no hold and goes again. Disconnecting the plan ends the hold too, for a candidate who bought a bigger plan |
| `rate_limited` | Yes | No | A `Retry-After` of 1 s or more holds the provider until then. With none, the run fails after 3 attempts |
| `provider_error`, `timeout`, `empty_reply` | Yes | Yes | The circuit |
| `network` | Yes | No | After 3 attempts, a `network` hold |
| `reply_cut` | No | No | The run fails and names the kind and the output limit |
| `reply_too_large` | No | No | The run fails |
| `model_unavailable` | No | No | A hold, and Casey asks for another model |
| `bad_request` | No | No | The run fails with the provider's message |
| `unknown_reply` | No | No | The run fails with the status and the body |
| `cli_missing`, `cli_signed_out`, `cli_pays_per_call`, `cli_overridden` | No | No | A hold, and Casey says how to fix it. Today the run fails, and the row in Settings says how to fix it |
| `cli_started_on_key` | No | No | The run fails, and no other call of the plan starts until a Test works or the candidate connects the plan again |
| `cli_unsupported` | No | No | The run fails, and the row in Settings says why the app can't use that plan |
| `no_model` | No | No | A hold, and Casey asks for a model |
| `spend_limit` | No | No | A hold until the period ends, and Casey names the limit |
| `cancelled` | No | No | The run ends `cancelled` |

- A run that meets an open hold of its provider turns `waiting` with `hold_id` and makes no call. A hold that needs the candidate has 1 Casey thread, and each new run on it adds no message. A run that waits on a hold with no Casey thread reads "Working" in Activity ([`ui.md` section 6][ui-notdrawn]).
- A hold clears when its cause goes: a new key saved, which clears `auth_failed`, `key_limit` and `credits_out`, a command signed in, the limit raised, a route moved, its `until_at` reached, a probe that succeeds, or "Try again" on its Casey card. Clearing it turns its runs `queued` in the same transaction and signals the dispatch loop. A route moved by `llm.routes.set` clears the hold for the runs of that kind only. A hold that opens again for the same cause adds no Casey message to its thread.
- The circuit: when the provider's last 5 ledger rows all failed with a code that counts, `complete` opens a hold with `until_at` 60 s on. The hold is `auth_failed` when all 5 were refused keys, and `paused` otherwise. When it ends, 1 queued run goes as the probe. A success closes the hold. A failure keeps it, with `until_at` at double the last wait, up to 1 hour: the wait is 60 s times 2 to the power of the failed probes since the hold opened, which the ledger counts.
- A lost network ([R2.33][r2-33]): an HTTP provider's `network` hold probes the provider's host with a TCP and TLS handshake, no model call, at recorded times 15 s, 30 s and 60 s after it opened, then every 5 minutes, and at each wake signal of the clock. A command has no host to probe, so its `network` hold ends at the same times, and 1 held run goes as the probe, as the circuit's does. A probe that finds no network ends within 20 s, because the app kills the command at its lost-network event. The first probe after a wake runs before any held run resumes.

### 5.5 Spend limits

- Before a paid call, `complete` checks the limits unless the candidate started the run, or the call is Casey's own `chat` turn. A run that Casey queued is checked, because 1 Casey turn can queue hundreds of paid calls. A paid call is one whose provider's costs come from the provider or the price list, or one on a plan whose last call was paid extra usage while the candidate allows that.
- The check sums `cost_usd` of `provider`, `price_list` and `extra_usage` rows since the start of the local month and the local day. At or past either limit, the call is refused before it is sent, with `spend_limit`.
- The limit's hold has `until_at` at the period's end: the next local midnight for the day, and the first local midnight of the next month for the month. It has 1 Casey thread per limit per period, `CaseyLimit` of [`ui.md` section 4.8][ui-casey], which names the limit that was reached. Raising or clearing the limit, or its `until_at`, clears it.
- Calls in flight finish, so spend can pass a limit by what the running calls cost.
- When a call's cost first takes spend past 80% of a limit, and "Tell me at 80% of a limit" is on, Casey sends 1 message with the card `limit_notice` and the app sends 1 OS notification. The app sends it only when no `limit_notice` message for that limit exists since the local month began, so each limit notifies at most once a month, and no column records it.

### 5.6 Actions and events

| Action | Cost, reversibility | What it does |
|---|---|---|
| `llm.providers.list` | Free, Read | Every provider with its company: preset or command, if the app can use it, who pays for its next call, connected or not, the key hint, why its last result was bad, and for a command how to sign in and where to install it. It starts no command |
| `llm.providers.connect` | Free, ReversibleWrite | Saves the provider row, and the key goes to the internal function `secrets::set` |
| `llm.providers.disconnect` | Free, ReversibleWrite | Deletes the row and the key; routes to it become off |
| `llm.providers.test` | LlmSpend, Read | [R3.10][R3.10], as an operation of kind `llm_test` in the `ai_requests` lane |
| `llm.subscriptions.check` | Free, Read | Asks `claude` who is signed in: `signed_in` with the account and the plan it names, `signed_out`, `pays_per_call`, `missing`, or `overridden` with the variable that names a key or another address |
| `llm.models.list` | Free, Read | A provider's models with their prices and the date each was checked |
| `llm.routes.get`, `llm.routes.set` | Free, Read / ReversibleWrite | The kind-to-model table, and `resume_waits`: the app keeps a resume that no model was asked to read, so the next model that gets `extract` reads it in 1 call |
| `llm.routes.set_all` | Free, ReversibleWrite | Gives every kind of work to 1 connected provider |
| `usage.summary` | Free, Read | For a range: spend, calls, runs, tokens and unknown-cost calls, by operation and by provider and model, and each limit's use. The totals of the range `day` cover this month, of `week` the last 4 weeks, and of `month` all the time since the first call. Its description says so, because Casey reads it to answer "What did AI cost me this month?" |
| `usage.calls` | Free, Read | Paged `llm_calls` rows, filterable by kind, model and date |
| `usage.plans` | Free, Read | Per plan: calls, an estimate at list prices, the command's share of the tokens from its last Test, and the newest `plan_report` of `claude` |

`llm.providers.list` reads the key hint of [section 5.2][s5.2] from the provider's row and never touches the keychain. `llm.models.list` reads the key only for a connection that has one at the user's own address, so Settings asks for that list only after a Test that worked. `llm.providers.connect` clears the provider's `auth_failed`, `key_limit` and `credits_out` holds.

The limits and "Calls at once" change through step 2's `settings.update`. The event `llm.changed` names a provider whose row or hold changed, and `usage.changed` fires when a ledger row is written or priced.

### 5.7 The UI

The canvas draws each screen, and this section names only what the canvas leaves open.

- **The list of providers** is 1 component, [`Providers.tsx`](../../ui/src/settings/Providers.tsx), for onboarding and Settings. It has 1 row per company, with the company's plan above its API key (Requirement, maintainer, 2026-12-26). A company whose plan is signed in has its options open. A plan that the app can't use says "Not supported yet" and why. In onboarding the candidate picks 1 provider for all the work, and the button reads "Continue with Claude Code". A command that is signed out shows what to type in Terminal, and the app asks again each time its window gets the focus and when a call lost the sign-in. A command that is missing shows a quiet line and "How to install". If the core refuses "Connect", the row says why.
- **Settings, AI models** follows [`ui.md` section 4.11][ui-settings]: the provider rows with their pills and Test, the form for the key inside its row with the address under "Advanced", the refused key's error and the field for a new key on that row, "Use for all work", "Which model does each job" with its 8 rows, and "How AI work waits".
- **Usage** follows [`ui.md` section 4.9][ui-usage]: the 4 tiles, "By operation", "Where it went, by provider and model" with "Cost from", "What your plans covered" and "Your limits". "An application cost" shows from step 11, which sends the first application.
- **Activity's Cost column** shows each run's cost, the sum of its ledger rows, with the source ([step 2 section 5.9][s2-5.9]). A run that waits on a hold with no Casey thread reads "Working" ([`ui.md` section 6][ui-notdrawn]).
- **Casey** shows `CaseyFailed`, `CaseyLimit` and `CaseyNoModel` from [`ui.md` section 4.8][ui-casey], and the card for a key past its own limit from [`ui.md` section 6][ui-notdrawn]. Each button calls the same action as Settings, so 1 path changes a key, a limit or a route.

**Built today: the retries, the holds, the 2 spend limits and Usage.** `gate::enter` in `crates/core/src/llm/gate.rs` checks the holds and the limits in the same write that keeps the call's `sent` row, so 2 calls can't pass a check together. Every kind of work goes through it. These parts differ from the sections above (Decisions taken by the agent):

- The schema is `crates/store/migrations/0013_limits.sql`. The holds of the 2 limits have the reasons `spend_limit_day` and `spend_limit_month`. A `model_unavailable` hold names its model, so the provider's other models go on.
- The first call after a hold's time is a real call, for a lost network too. If it works, every waiting run goes on. The app opens no TCP connection to test the network, and nothing calls `clock.wake()` yet, so a wake of the computer does not end a wait early.
- `llm.holds.list` names what stops calls now, and the plans whose calls cost extra now. `llm.holds.retry` is "Try again" on a provider's row: it ends the wait, and 1 run tries. It does not end the wait for a used-up plan whose reset time is known.
- A run that waits starts again from its input, and gets each answer it already has from the ledger, with no call. `llm_calls.answer` keeps an answer until its operation ends, and `llm_calls.request_hash` names the request it is for. If the resume or the posting changed meanwhile, the request is another one, so the app asks again.
- The candidate's own runs go past a spend limit: the score of 1 open job, the job titles they asked for and a tailored resume. If the app's own call for that job or those titles already waits or runs, it becomes the candidate's, so the limit stops it no more and only 1 call is paid. "Score now" over the list is the app's own work, because 1 press can start hundreds of calls, so the limits stop it.
- A call whose cost nobody knows adds no dollars. Usage counts these calls beside each limit: "Calls the limit does not count, because nobody knows their cost".
- There is no event `llm.changed` or `usage.changed`. The window reads the holds and the usage again on `operation.changed`, on focus and after a change of a provider or a limit.
- Until Casey exists, a line across the top of each screen says what stopped the work and opens the place that fixes it.

These parts are not built: the holds `cli_missing` and `cli_signed_out`, the shares of a plan, the delete of a conversation that a crash left behind, the lookup of a cost that arrives later (a call cut off half way stays `unknown`), the reset time inside a key limit's reply, the notice at 80% of a limit, `usage.calls`, `usage.plans`, the `no_model` hold, and the check of the price list's age.

### 5.8 The fakes and the live suite

- `crates/fake-llm` is test-only, and the release-tree check of step 1 keeps it out of the release build. Its server speaks both formats and replays recordings in `fixtures/llm/`, keyed by the SHA-256 of the canonical request body. It logs every request below its own address with its headers, which [I4][i4] and J3.8 read. Any other request gets a 404 and does not count, because another program can still call the server that had this port before. It scripts each failure of [the test plan's section 7.2][t7.2], every row of the tables of [section 5.4][s5.4], an error inside a 200 stream, a stall, a cancel with a later cost, and a kill between send and reply whose cost its lookup reports later. A row measured in the lab replays its recorded body, and a row from a provider's docs replays the docs' example, and its fixture names that page.
- A request with no recording gets status 599 and the hash, so the test fails and names the command that records it. A prompt change therefore fails CI until its recording is made again on this Mac.
- [`fake_cli`](../../crates/fake-llm/src/bin/fake_cli.rs) acts as `claude`. It plays the runs that a test writes beside it. It writes its folder, that folder's mode, the names of its environment, its arguments and its standard input to a log. It can hang, start a child, end with a code and report a lost network.
- Weekly, [J0.3][j0] sends each recorded request to the real provider and compares the reply's field paths and types. Only OpenRouter's 2 formats can be recorded today. The other presets' fixtures come from their docs and say so, until the maintainer gives a key for each.
- `crates/core/tests/live_llm.rs` builds only with the features `live-llm` and `test-seams` and runs on this Mac before each verdict on a step 3 pull request, and nightly. It reads OpenRouter's key from the lab's Keychain item with the `security` command into a `Secret`. A run costs under $0.001.
- It checks both formats, a JSON reply, a cancel and its cost, a process killed mid-call whose cost the next start reads, a refused key on each preset, an unknown model, a request past the key's limit, and a signed-in `claude` with its version.
- Its sum check reads the key's usage 10 s, 30 s, 70 s, 150 s and 310 s after the last ledger row settled, each through `Clock::until`. It passes at the first 2 reads in a row that equal the ledger's sum, because 1 read of the key's usage went back down after it matched ([kill run 1][ev-kill1]). At 310 s it fails and names both sums.

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| Each HTTP format against the fake server: text, usage, OpenRouter's cost, the usage in the last chunk, a 429 with `Retry-After`, a 500 then success, a 21 MB body, a stall past each deadline, a cancel mid-stream, and the request's headers | Rust integration | [R3.2][R3.2], [R3.8][R3.8], [R3.15][R3.15], [R3.16][R3.16] |
| Every row of the tables of [section 5.4][s5.4], before the stream and inside it, gives its code, and a 401, 402 or 403 that no row names gives `unknown_reply` with its body. Only `auth_failed`, after 5 in a row, opens Casey's key thread. `key_limit` holds the provider, and `refused_content` fails 1 call and holds nothing | Rust unit and integration with the fake | [R3.21][R3.21] |
| `claude` against `fake_cli`: the event parses, the folder empty and closed to other users, the key variables absent, the prompt only on standard input, each argument that keeps its tools and settings off, a timeout and a normal end that both end a grandchild, a cancel within 2 s, the sign-in asked before every call, a key in place of the plan, paid extra usage while it is off and while it is on, and a lost-network event | Rust integration on 3 OSes | [R3.4][R3.4], [R3.6][R3.6] |
| A quit during a call, by the window, by each signal and by the quit event of macOS, ends `claude` and its child. So does a `SIGKILL` of the app: [`quit.rs`](../../crates/app/tests/quit.rs) | Rust, on the real event loop | [R3.4][R3.4] |
| A process that a kill missed gets another after its `exec` or after its birth. A quit with a command that does not end returns after `CLI_END` and leaves the folder and the file. A process that ends before the kill of the next start is no failure: [`group.rs`](../../crates/core/src/llm/group.rs), [`tools.rs`](../../crates/core/src/llm/tools.rs), [`left.rs`](../../crates/core/src/llm/left.rs) | Rust unit | [R3.4][R3.4] |
| A killed app takes `claude` and its child with it, 20 of 20 times. If the shell beside them was killed first, the next start ends both. It ends no process whose start time differs from the file. A kill at the start of a call leaves no prompt after the next start, 10 of 10 times, and the next start removes no folder but the one of the file: [`crash.rs`](../../crates/fake-llm/tests/commands/crash.rs) | Rust integration on 3 OSes | [R3.4][R3.4] |
| Every request writes 1 `llm_calls` row, committed as `sent` before the fake receives the request, and a refusal before sending writes none. A crash between send and reply leaves 1 `sent` row, which the next start turns `interrupted` and prices by its lookup or `unknown`. The provider's cost wins over the list, a tier applies past its prompt tokens, an unpriced model stores NULL, and a `pending` row gets its cost at the lookup's recorded time or turns `unknown` after the sixth | Rust integration and [P13][vp13] | [R3.5][R3.5], [R3.6][R3.6] |
| The circuit opens after 5 counted failures, and as `auth_failed` after 5 refused keys. It probes once at 60 s on the clock seam, doubles its wait after each failed probe up to 1 hour, and `llm.providers.list` reports it | Rust unit and [P14][vp14] | [R3.9][R3.9] |
| The key hint for each key of [section 5.2][s5.2], the database after a save holds no more of the key than the hint, the logs hold none of it, and `llm.providers.list` answers on a keychain that refuses every use | Rust unit | [R3.12][R3.12] |
| Routes: a kind routed off makes 0 calls and holds its run; `draft` resolves by its own kind | Rust unit | [R3.7][R3.7] |
| Holds: a refused key holds 3 runs with 1 Casey message and 0 more calls; a new key requeues them, and no work already done runs again; a plan cap clears at its reset time; a moved route frees only that kind's runs | Rust integration with the fake | [R3.17][R3.17] |
| Spend limits: app work and runs that Casey queued stop at each limit, the candidate's runs and Casey's chat turns go on, plan and local calls go on, the hold ends at the period's end, and the 80% message comes once per limit per month | Rust integration on the clock seam | [R3.20][R3.20] |
| Lanes: 100 queued `score` runs from a schedule and 1 `llm_test` from the candidate: the test starts within 1 dispatch pass | Rust integration with the fake | [R3.13][R3.13], [R3.14][R3.14] |
| `providers.rs` and `prices.rs` carry a `checked` date within 30 days on the release workflow, and every default model has a price row | CI on the release workflow | [R3.11][R3.11] |
| Settings, AI models and Usage in every state of [`ui.md` section 5][ui-5], light and dark, Arabic, axe | J rows | [R3.10][R3.10], [R3.18][R3.18], [R3.19][R3.19] |
| The live suite of [section 5.8][s5.8] | Live, on this Mac | [R3.6][R3.6], [R3.10][R3.10] |

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T3.1 | The 2 HTTP formats, streaming, cancel, the deadlines, the error tables of [section 5.4][s5.4], the fake server and the first OpenRouter recordings | Step 2's clock | The HTTP and error-table tests in [section 6][s6] pass |
| T3.2 | `claude` with its flags, the prompt on standard input, the process-tree kill, the lost-network event, sign-in state and `fake_cli` | T3.1 | The command tests pass on all 3 CI legs |
| T3.3 | The migrations of [section 5.3][s5.3], the `sent` row and its settle at start, cost resolution, the `pending` lookups, and `providers.rs` with its key prefixes and `prices.rs`, checked live on the task's day | T3.1, T2.13 | The ledger tests and P13 pass; the closing comment lists each model and price with its source |
| T3.4 | `complete`: routes, retries, the ledger write per attempt, and the lane that follows who asked | T3.2, T3.3 | The route and lane tests and P14's attempts pass |
| T3.5 | Holds, `key_limit`, the circuit with its `auth_failed` form, and the network probes | T3.4 | The hold and circuit tests and P14's circuit pass |
| T3.6 | The spend limits and the 80% message | T3.5 | The limit tests pass |
| T3.7 | The provider and route actions, the key hint, and Settings, AI models, in 13 languages | T3.5 | The key hint test passes. Screenshots of every state, looked at, axe clean |
| T3.8 | The usage actions, Usage with its limits, Settings' read-only group "Your spend limits", and Activity's Cost column, in 13 languages | T3.6 | Screenshots of every state, looked at, axe clean |
| T3.9 | The live suite, its nightly job and the LLM leg of J0.3 | T3.7, T3.8 | The live suite passes on this Mac, with its spend |

Step 2's T2.13, Casey's questions, lands in step 3 before T3.3, and its migration is `0006_chats.sql`.

## 8. Exit check

1. [Section 6][s6] passes on CI, the command tests on all 3 OSes.
2. The live suite passed on this Mac at the last pull request's head, with its spend.
3. The release workflow's freshness check is in place.
4. Budgets hold. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 4, task T4.1, as next.

<!-- link targets -->
[plan]: ../plans/2026-12-23-step-03-llm.md
[adr5]: ../adr/0005-the-model-client.md
[ev]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/README.md
[ev2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/README.md#second-pass-the-verifiers-3-defects-2026-12-23
[ev-luna]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/live/json-luna.json
[ev-glm]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/live/json-glm-flash.json
[ev-kill]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/kill
[ev-kill1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/kill/run1-after_chunks.json
[ev2-errors]: https://github.com/findsyoujobs/findsyoujobs-lab/tree/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/errors
[ev2-limit]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/errors/over-key-limit.json
[ev2-claude]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/cli2/claude-tokens.jsonl
[ev2-tools]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/cli2/tools-in-headless-mode.json
[ev2-net]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/cli2/no-network-first-event.json
[s-codex]: https://github.com/openai/codex/blob/rust-v0.175.0/codex-rs/core/src/tools/spec_plan.rs#L1457
[s-agy]: https://antigravity.google/docs/permissions/?tab=cli
[s-job]: https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects
[s-pdeathsig]: https://man7.org/linux/man-pages/man2/pr_set_pdeathsig.2const.html
[s-grok]: https://github.com/xai-org/grok-build/blob/main/crates/codegen/xai-grok-pager/docs/user-guide/14-headless-mode.md
[ev-claude-events]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/cli/claude-stream-events.txt
[d-or-b]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openrouter-errors-budget.png
[d-or-m]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openrouter-errors-moderation.png
[d-or-c]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openrouter-errors-content-policy.png
[d-or-r]: https://openrouter.ai/docs/api_reference/errors-and-debugging#content-policy
[d-or-s]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openrouter-errors-midstream.png
[d-an-e]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/anthropic-errors.png
[d-an-r]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/anthropic-streaming-refusals.png
[d-an-s]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/anthropic-stream-error-event.png
[d-za]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/zai-error-codes.png
[d-za-c]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/zai-chat-completion.png
[d-oc]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/opencode-console-endpoints.png
[d-an-4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/anthropic-errors-402-403.png
[d-an-c]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/anthropic-errors-spend-cap-code.png
[d-oa-4]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openai-error-codes-429.png
[d-oa-5]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openai-error-codes-429-more.png
[d-oa-f]: https://developers.openai.com/api/reference/resources/chat/subresources/completions/streaming-events
[d-za-1]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/zai-error-codes-1213-1302.png
[d-za-2]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/zai-error-codes-1309-1315.png
[d-or-l]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/openrouter-error-codes.png
[d-rows]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/docs/error-rows.txt
[R3.2]: 03-llm.md#r3-2
[R3.4]: 03-llm.md#r3-4
[R3.5]: 03-llm.md#r3-5
[R3.6]: 03-llm.md#r3-6
[R3.7]: 03-llm.md#r3-7
[R3.8]: 03-llm.md#r3-8
[R3.9]: 03-llm.md#r3-9
[R3.10]: 03-llm.md#r3-10
[R3.11]: 03-llm.md#r3-11
[R3.12]: 03-llm.md#r3-12
[R3.13]: 03-llm.md#r3-13
[R3.14]: 03-llm.md#r3-14
[R3.15]: 03-llm.md#r3-15
[R3.16]: 03-llm.md#r3-16
[R3.17]: 03-llm.md#r3-17
[ev-or-list]: https://github.com/findsyoujobs/findsyoujobs-lab/blob/main/coding-agent/evidence/2026-12-23-step-03-prototypes/out/live/models-excerpt.json
[l-r6-26]: 06-scoring.md#r6-26
[l-r6-27]: 06-scoring.md#r6-27
[l-price-of-a-press]: 06-scoring.md#551-the-price-of-a-press
[R3.18]: 03-llm.md#r3-18
[R3.19]: 03-llm.md#r3-19
[R3.20]: 03-llm.md#r3-20
[R3.21]: 03-llm.md#r3-21
[r2-33]: 02-store-and-runner.md#r2-33
[r7-25]: 07-tailoring.md#r7-25
[r13-3]: 13-chat-agent.md#r13-3
[s13-5.2]: 13-chat-agent.md#52-the-tables
[s2-5.9]: 02-store-and-runner.md#59-the-ui
[s5.1]: #51-the-module
[s5.2]: #52-providers-models-and-prices
[s5.3]: #53-the-migrations
[s5.4]: #54-retries-holds-and-the-circuit
[s5.8]: #58-the-fakes-and-the-live-suite
[s6]: #6-tests
[spec]: ../docs/spec.md
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[s10.3]: ../docs/design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s9.1]: ../docs/design/product-and-build.md#91-the-model-is-the-main-cost
[d19.8]: ../docs/design/product-and-build.md#198-users-journeys-and-screens-in-v010-and-v011
[brief]: ../docs/design/product-and-build.md#19-the-build
[i4]: ../docs/test.md#i4
[j0]: ../docs/test.md#j0
[t7.2]: ../docs/test.md#72-where-each-tests-data-comes-from
[vp13]: ../docs/verify.md#p13
[vp14]: ../docs/verify.md#p14
[datamodel-4.1]: ../../../finds-you-jobs/docs/internal/data-model.md#41-operationsinput_snapshot-result_ref-and-usage
[queueing-3]: ../../../finds-you-jobs/docs/internal/queueing.md#3-the-problem
[queueing-4]: ../../../finds-you-jobs/docs/internal/queueing.md#4-who-asked-for-it
[queueing-5]: ../../../finds-you-jobs/docs/internal/queueing.md#5-the-2-choices
[releasechecklist-1]: ../../../finds-you-jobs/docs/internal/release-checklist.md#1-every-model-a-user-can-pick-is-real-and-current
[talk]: ../talk.md
[ui-casey]: ui.md#48-casey
[ui-usage]: ui.md#49-usage
[ui-settings]: ui.md#411-settings
[ui-notdrawn]: ui.md#6-not-drawn
[ui-5]: ui.md#5-states-every-screen-shows
[values-items]: ../VALUES.md#what-we-stand-for
