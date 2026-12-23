# Step 3: LLM access and the cost ledger

## 1. Outcome

The user connects the LLM they already pay for (a logged-in `claude`, `codex` or `agy` CLI, or an API key, or a local server), tests it with 1 click, picks which model does which job, and sees every call's tokens and dollars on the new Usage screen. Every later step that calls a model goes through this crate and lands in this ledger.

## 2. Scope

**In.** The `llm` crate: 1 `complete` call over 2 HTTP wire formats and 3 CLI engines; the provider presets; per-kind routing; retries; the circuit per provider; the price table; the cost ledger. Settings, AI providers. The Usage screen with its Costs section. The AI lanes in the runner.

**Out.**

- The Prompts pane: step 6, with the first prompt kind (`score`).
- Jev's decisions client: step 6, where scoring first calls it.
- Tool use for the chat agent: step 13.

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

**Facts to carry** ([design section 19][brief], "LLM calls"): on the old app the `claude -p` wrapper cost 2 to 3 times the app's own prompt on every scoring call, because the CLI's own context rides along. A direct HTTP call to a cheap model can cost about 1/11th of the CLI path for scoring. The Usage screen shows this, per model.

**Defects never to copy** (Fact):

1. A model picker was keyed on the prompt name, so `networker_draft`, which runs as `draft`, found no route and had no picker anywhere (old app D48). Here routes are keyed on the operation kind only.
2. `apply_runs.usage` said `cost_usd` where `operations.usage` said `usd`, and a silent zero-cost bug followed ([`data-model.md` section 4.1][datamodel-4.1], commit `6c29d83`). Here there's 1 ledger table with 1 column name.
3. An open circuit (a revoked key) showed nowhere on the provider row (old app S-C16, open). Here the row shows it.

## 4. Requirements

| # | Requirement | Label, source |
|---|---|---|
| <a id="r3-1"></a>R3.1 | The `llm` crate exposes 1 call: `complete(request) -> Result<Reply, LlmError>`, where a request carries the kind, the system prompt, the messages, an optional image, and the operation id | Requirement, [design section 19][brief] |
| <a id="r3-2"></a>R3.2 | 2 HTTP wire formats: Anthropic Messages, and OpenAI-style `/chat/completions`. No provider SDK | Requirement, [design section 19][brief] |
| <a id="r3-3"></a>R3.3 | The HTTP presets anthropic, openrouter, openai, local, zai, zai-coding and opencode ship, with the CLI engines claude, codex and agy. The app marks agy experimental | Requirement, old app `engine_config.py` |
| <a id="r3-4"></a>R3.4 | A CLI engine runs in a new empty temp folder, with the provider's API-key variables removed from its environment, its whole process tree killed on timeout or cancel | Requirement, [design section 19][brief], old app F-L9 |
| <a id="r3-5"></a>R3.5 | Every call, success or failure, writes 1 row to `llm_calls` with its operation id, provider, model, tokens in and out, cache tokens, cost, latency and outcome | Requirement, [design section 19][brief] |
| <a id="r3-6"></a>R3.6 | Cost comes from the provider when it reports one (OpenRouter's `usage.cost`, the claude CLI's `total_cost_usd`). Else from the price table. Else it's stored as unknown (NULL), never guessed, and the Usage screen counts unknown-cost calls separately | Requirement, [design section 19][brief]; Python price map |
| <a id="r3-7"></a>R3.7 | Each LLM kind routes to 1 provider and model, or to "off". Routes are keyed on the operation kind | Requirement, old app D48 |
| <a id="r3-8"></a>R3.8 | A call retries up to 3 attempts on a 429, a 5xx, a network error or an empty reply, with full-jitter exponential backoff. It honours `Retry-After` up to 60 s when a user waits, 300 s when nobody does. A 400, 401, 403 or 404 fails at once | Requirement, old app `completion_retry.py` |
| <a id="r3-9"></a>R3.9 | Per provider, 5 consecutive failed calls open a circuit. While open, calls fail at once with `provider_paused` and the time left; after 60 s, 1 probe goes through and its result closes or reopens it. Settings shows an open circuit on the provider's row | Requirement, old app `circuit.py`, S-C16 |
| <a id="r3-10"></a>R3.10 | "Test" on a provider makes 1 real call with a 1-token reply (HTTP) or a 1-word prompt (CLI) and shows the model that answered, the latency, and the cost | Requirement, Python verify |
| <a id="r3-11"></a>R3.11 | A model list offers only models the provider serves today. The price table and the model chips carry the date they were last checked and the source, and the release workflow fails when that date is more than 30 days old | Requirement, old app [`release-checklist.md` section 1][releasechecklist-1] |
| <a id="r3-12"></a>R3.12 | API keys live in the keychain (step 2). The database holds the provider row and a masked hint | Requirement, [design section 19][brief] |
| <a id="r3-13"></a>R3.13 | The AI lanes: `ai_requests` (cap 4: LLM kinds asked for by the user or the agent), `ai_writing` (cap 4: tailor, cover, draft), `scoring` (score the app or a schedule asked for; cap = Parallel AI calls, 1 to 20 or unlimited, default 4). Step 11 adds `extract` (cap 1) with its kind. Under "1 queue for all AI work" they merge into 1 lane capped at Parallel AI calls | Requirement, old app D50, D51, [`queueing.md` section 5][queueing-5] |
| <a id="r3-14"></a>R3.14 | A user's request never waits behind the app's own AI backlog under the default queue choice | Requirement, [`queueing.md` section 3][queueing-3] |
| <a id="r3-15"></a>R3.15 | A call's response is capped at 20 MB; a larger one fails with `reply_too_large` | Requirement, old app `engines_http.py` |
| <a id="r3-17"></a>R3.17 | Each provider reports its state: ready, rate-limited, sign-in needed, cap reached or down. When a provider reaches its cap, only the work routed to it waits. The user can route that kind to another provider, and the queued requests and drafts move there without starting over. A subscription CLI's cap shows with the time it resets, and scheduled work spreads over the day | Requirement, [design section 10.3][s10.3] and [section 9.1][s9.1] |
| <a id="r3-18"></a>R3.18 | Every cost on screen says where it came from: the provider's report, the price table, or the app's estimate. A CLI subscription reports no cost, so its calls show "estimate" | Requirement, [design section 10.3][s10.3] |
| <a id="r3-19"></a>R3.19 | Settings, AI models shows each kind of work as 2 menus: the provider, then that provider's models. With 1 provider set up, the provider menu is shown and turned off. With no provider, the model menu reads "No model" and the work is off | Decision, maintainer, 2026-12-20, the screen review, round 5 |
| <a id="r3-16"></a>R3.16 | Requests carry the user agent `findsyoujobs/<version>` and nothing that identifies the user beyond what the provider needs | Constraint, [`VALUES.md` item 7][values-items] |

## 5. Design

### 5.1 The crate

```rust
// crates/llm
pub struct Request {
    pub kind: Kind,                // the operation kind that routes it
    pub operation_id: OperationId,
    pub system: String,
    pub messages: Vec<Message>,    // role + text
    pub image: Option<Png>,        // vision fills (step 11); refused by a text-only model with `no_vision`
    pub max_tokens: u32,
}
pub struct Reply { pub text: String, pub model: String, pub usage: Usage }

pub async fn complete(ctx: &LlmCtx, req: Request, cancel: &CancellationToken) -> Result<Reply, LlmError>;
```

- `complete` resolves the route for `req.kind`, checks the circuit, runs the engine with retries, writes the `llm_calls` row, and returns. It's the only function that spends money on a model.
- Engines are 1 enum, `Engine { Anthropic, OpenAiCompatible { base_url }, ClaudeCli, CodexCli, AgyCli }`, with 1 `match` in `run`. No trait: 5 variants of 1 job, and the match keeps every engine's quirks in 1 file.
- HTTP goes through 1 shared `reqwest::Client` (rustls, connection reuse), built once in `LlmCtx`.
- A CLI engine runs through `tokio::process::Command` with `kill_on_drop(true)`, in a new process group (Unix) or a job object (Windows), with the cancel token and a timeout (600 s default, per kind) selected against the child.

### 5.2 Providers and models

`crates/llm/providers.toml`, compiled in:

```toml
checked = "YYYY-MM-DD"   # the date someone last checked every row below
[anthropic]
format = "anthropic"
base_url = "https://api.anthropic.com"
models = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5", "claude-fable-5-1"]
default = "claude-sonnet-5-5"
source = "https://docs.anthropic.com/en/docs/about-claude/models"
# … openrouter, openai, local (no base_url; the user gives it), zai, zai-coding, opencode
```

`crates/llm/prices.toml`: per model, USD per 1M input and output tokens, with `checked` and `source`. The first commit re-checks every row against each provider's live model list and pricing page on the task's day. The old app's map (`engines_http.py` lines 131 to 150, checked 2026-10-12) is a starting list to re-check, never to copy blind.

### 5.3 Migration 0002

```sql
CREATE TABLE llm_providers (
  provider      TEXT PRIMARY KEY,           -- a key of providers.toml, or 'claude-cli' | 'codex-cli' | 'agy-cli'
  base_url      TEXT,                       -- only for 'local', or an override
  default_model TEXT,
  key_hint      TEXT,                       -- 'sk-…4f2a'; the key itself is in the keychain under llm/<provider>
  enabled       INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0,1)),
  added_at      INTEGER NOT NULL
);

CREATE TABLE llm_routes (
  kind     TEXT PRIMARY KEY,                -- score | tailor | cover | extract | draft | apply | chat
  provider TEXT REFERENCES llm_providers(provider) ON DELETE SET NULL,  -- NULL means off
  model    TEXT
);

CREATE TABLE llm_calls (
  id             TEXT PRIMARY KEY,
  operation_id   TEXT,                      -- no FK: the ledger outlives pruned operations
  kind           TEXT NOT NULL,
  provider       TEXT NOT NULL,
  model          TEXT NOT NULL,
  tokens_in      INTEGER,
  tokens_out     INTEGER,
  tokens_cache_read  INTEGER,
  tokens_cache_write INTEGER,
  cost_usd       REAL,                      -- NULL: unknown
  cost_source    TEXT CHECK (cost_source IN ('provider','price_table')),
  latency_ms     INTEGER NOT NULL,
  attempt        INTEGER NOT NULL,          -- 1 to 3
  outcome        TEXT NOT NULL CHECK (outcome IN ('ok','failed','cancelled')),
  error_code     TEXT,
  created_at     INTEGER NOT NULL
);
CREATE INDEX ix_llm_calls_created ON llm_calls (created_at);
CREATE INDEX ix_llm_calls_operation ON llm_calls (operation_id);
CREATE INDEX ix_llm_calls_kind_created ON llm_calls (kind, created_at);
CREATE INDEX ix_llm_calls_model_created ON llm_calls (model, created_at);

ALTER TABLE settings ADD COLUMN llm_concurrency INTEGER NOT NULL DEFAULT 4;  -- 0 means unlimited
```

`llm_calls` is never pruned by maintenance: at about 200 bytes a row, 1 million calls is about 200 MB, and the ledger is the user's spend history (Decision taken by the agent). Row D125 of [`spec.md`][spec] covers pruning, due when any install's ledger passes 1 million rows.

### 5.4 Retries and the circuit

- Backoff: attempt k waits `uniform(0, min(cap, 2 s * 2^k))`, cap 30 s, waking every 250 ms to check the cancel token.
- `LlmError` carries a code: `provider_paused`, `auth_failed`, `quota_exceeded`, `rate_limited`, `provider_error`, `network`, `timeout`, `reply_too_large`, `empty_reply`, `no_vision`, `cli_missing`, `cli_not_logged_in`, `route_off`, `cancelled`. Each has an i18n string.
- The circuit lives in `LlmCtx`, keyed by provider, in memory: a restart closes every circuit, which is what a user who just fixed a key expects.

### 5.5 Actions

| Action | Cost, reversibility | What it does |
|---|---|---|
| `llm.providers.list` | Free, Read | Every provider: preset or CLI, connected or not, the key hint, the circuit state, and for a CLI whether it's installed and logged in |
| `llm.providers.connect` | Free, ReversibleWrite | Saves the provider row, and the key goes to the internal function `secrets::set` |
| `llm.providers.disconnect` | Free, ReversibleWrite | Deletes the row and the key; routes to it become off |
| `llm.providers.test` | LlmSpend, Read | [R3.10][R3.10], as an operation of kind `llm_test` in the `ai_requests` lane |
| `llm.routes.get`, `llm.routes.set` | Free, Read / ReversibleWrite | The kind-to-model table |
| `usage.summary` | Free, Read | Totals for a date range: spend, calls, tokens, unknown-cost calls; by kind and by model |
| `usage.calls` | Free, Read | Paged `llm_calls` rows, filterable by kind, model and date |

### 5.6 The UI

**Settings, AI providers** (Casey group). Sections:

1. **Connected.** 1 row per connected provider: its name, "Logged in as …" for a CLI or the key hint, the default model, a circuit badge when open ("Paused for 42 s after 5 failures: <error>"), and Test and Remove.
2. **Add a provider.** Every provider of [R3.3][R3.3] as a row. A CLI row says whether its binary is on the PATH and logged in, and how to install or log in when not. A key row opens a dialog (`sm`) for the key, and the base URL for local. Saving runs Test.
3. **Which model does what.** 1 row per routed kind with a plain-words name ("Scoring jobs", "Tailoring resumes", "Cover letters", "Reading your resume", "Referral messages", "Filling applications", "Casey"), a provider and model select, and "Off". A row for a kind whose step hasn't landed doesn't show.
4. **How AI work waits.** "Parallel AI calls" (1 to 20, or Unlimited) and the queue choice (per kind, the default, or 1 queue), each with the trade-off line from [`queueing.md` section 5][queueing-5].

**Usage** (opened from the Usage row at the bottom of the sidebar, [`ui.md` section 4.1][ui-4.1]). The header "Usage" with a date range (7 days, 30 days, all time). A row of 4 tiles: total spend, calls, average per operation, unknown-cost calls. "Spend by kind" and "Spend by model" as bar lists. Usage holds the money alone: every run and every send is listed on Activity ([step 2 section 5.9][s2-5.9]), which carries each operation's cost and model. A model row on the CLI path shows its spend next to a direct call's estimate at price-table rates, so the 2-to-3-times overhead is visible ([section 3][s3]).

## 6. Tests

| Test | Kind | Proves |
|---|---|---|
| Each HTTP format against a local mock server built from recorded responses (`fixtures/llm/`): text, usage, OpenRouter cost, a 429 with `Retry-After`, a 500 then success, a 401, an oversized body | Rust integration | [R3.2][R3.2], [R3.6][R3.6], [R3.8][R3.8], [R3.15][R3.15] |
| Each CLI engine against a fake binary on the PATH (a test script that prints recorded output, sleeps, or exits non-zero): JSON parse, JSONL parse, plain text, timeout kills the whole tree (a grandchild process is gone), cancel within 2 s, API-key variables absent in the child's environment, the temp folder empty at start | Rust integration on 3 OSes | [R3.4][R3.4] |
| Every call writes 1 `llm_calls` row, failures and cancels included; cost from the provider wins over the price table; an unpriced model stores NULL | Rust integration | [R3.5][R3.5], [R3.6][R3.6] |
| The circuit opens after 5 failures, rejects without counting, probes once at 60 s (fake clock), and `llm.providers.list` reports it | Rust unit | [R3.9][R3.9] |
| Routes: a kind routed off returns `route_off` without a call; `draft` resolves by its own kind | Rust unit | [R3.7][R3.7] |
| A fake CLI that answers "session limit, resets 3:40am": its provider shows cap reached with the reset time; another provider's kinds keep running; rerouting moves the queued requests, and none starts over | Rust integration with fake engines | [R3.17][R3.17] |
| Each cost row carries its source; a CLI call shows "estimate" | Rust unit | [R3.18][R3.18] |
| Lanes: 100 queued `score` operations from a schedule and 1 user `llm_test`: the test starts within 1 dispatch pass; with "1 queue", it starts when the first running call ends | Rust integration with a fake engine | [R3.13][R3.13], [R3.14][R3.14] |
| `providers.toml` and `prices.toml` carry a `checked` date within 30 days on the release workflow; every `default` model has a price row | CI on the release workflow | [R3.11][R3.11] |
| Settings, AI providers: no provider, a logged-in CLI, a key provider, a test in flight, a failed test, an open circuit, the routing table. Usage: empty, a week of fixture calls, unknown-cost calls. Light, dark, Arabic, axe | Playwright | [`ui.md` section 5][ui-5] |
| Live: on the maintainer's machine, Test on the `claude` CLI (subscription) and on 1 API key; both rows land in the ledger with costs that match the provider's console within 1 cent | live | [R3.6][R3.6], [R3.10][R3.10] |

The fake engine for CI is a provider preset that only `devbridge` and tests can select; a release build has no route to it (the release-tree check from step 1 covers its crate feature).

## 7. Tasks

| # | Outcome | Depends on | Done check |
|---|---|---|---|
| T3.1 | `crates/llm`: request and reply types, the 2 HTTP formats, the shared client, the mock-server tests | Step 2 | The HTTP tests in [section 6][s6] pass |
| T3.2 | The 3 CLI engines with process-tree kill and cancel | T3.1 | The CLI tests pass on all 3 CI legs |
| T3.3 | Migration 0002, the ledger writes, cost resolution, `providers.toml` and `prices.toml` checked live on the task's day | T3.1 | The ledger tests pass; the closing comment lists each model and price with its source |
| T3.4 | Retries, the circuit, routing, the AI lanes and the 2 settings | T3.3 | The circuit, route and lane tests pass |
| T3.5 | The actions of [section 5.5][s5.5] and their events | T3.4 | `pnpm codegen` clean; dispatcher tests for each action |
| T3.6 | Settings, AI providers and the Usage screen, in 13 languages | T3.5 | Screenshots of every state, looked at, axe clean |
| T3.7 | The live check on the maintainer's machine | T3.6; the maintainer | The ledger rows match the provider consoles |

## 8. Exit check

1. [Section 6][s6] passes on CI, the CLI tests on all 3 OSes.
2. The live check is recorded on T3.7.
3. The release workflow's freshness check is in place.
4. Budgets hold. A fresh agent passed the step's pull requests in the Shipping step of the [build flow][build-flow].
5. [`talk.md`][talk] names step 4, task T4.1, as next.

<!-- link targets -->
[R3.10]: 03-llm.md#r3-10
[R3.3]: 03-llm.md#r3-3
[s5.5]: #55-actions
[spec]: ../docs/spec.md
[build-flow]: ../agents/build-flow.md#the-flow-for-a-build-step
[R3.17]: 03-llm.md#r3-17
[R3.18]: 03-llm.md#r3-18
[s10.3]: ../docs/design/product-and-build.md#103-the-candidates-own-key-subscription-agent-and-workflow
[s9.1]: ../docs/design/product-and-build.md#91-the-model-is-the-main-cost
[R3.11]: 03-llm.md#r3-11
[R3.13]: 03-llm.md#r3-13
[R3.14]: 03-llm.md#r3-14
[R3.15]: 03-llm.md#r3-15
[R3.2]: 03-llm.md#r3-2
[R3.4]: 03-llm.md#r3-4
[R3.5]: 03-llm.md#r3-5
[R3.6]: 03-llm.md#r3-6
[R3.7]: 03-llm.md#r3-7
[R3.8]: 03-llm.md#r3-8
[R3.9]: 03-llm.md#r3-9
[brief]: ../docs/design/product-and-build.md#19-the-build
[datamodel-4.1]: ../../../finds-you-jobs/docs/internal/data-model.md#41-operationsinput_snapshot-result_ref-and-usage
[queueing-3]: ../../../finds-you-jobs/docs/internal/queueing.md#3-the-problem
[queueing-4]: ../../../finds-you-jobs/docs/internal/queueing.md#4-who-asked-for-it
[queueing-5]: ../../../finds-you-jobs/docs/internal/queueing.md#5-the-2-choices
[releasechecklist-1]: ../../../finds-you-jobs/docs/internal/release-checklist.md#1-every-model-a-user-can-pick-is-real-and-current
[s2-5.9]: 02-store-and-runner.md#59-the-ui
[s3]: #3-what-the-old-app-teaches
[s6]: #6-tests
[talk]: ../talk.md
[ui-4.1]: ui.md#41-the-sidebar
[ui-5]: ui.md#5-states-every-screen-shows
[values-items]: ../VALUES.md#what-we-stand-for
