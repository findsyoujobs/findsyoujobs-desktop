import type { Input } from "../api/client";
import type { Billing, Company, ErrorCode, Kind, KnownProvider, LastTest, Operation, Provider, Providers, Route, Subscription, TestAnswer } from "../api/types";

const kinds: readonly Kind[] = ["score", "tailor", "cover", "research", "extract", "draft", "apply", "chat", "mail"];
type Preset = { company: Company; address?: string; sign_in?: string; billing?: Billing; unsupported?: true };
const presets: Readonly<Record<Provider, Preset>> = {
  claude: { company: "anthropic", sign_in: "claude auth login" },
  anthropic: { company: "anthropic", address: "https://anthropic.example" },
  codex: { company: "openai", billing: "plan", unsupported: true },
  openai: { company: "openai", address: "https://openai.example/v1" },
  agy: { company: "google", billing: "plan", unsupported: true },
  google: { company: "google", address: "https://google.example" },
  grok: { company: "xai", billing: "plan", unsupported: true },
  xai: { company: "xai", address: "https://xai.example/v1" },
  "zai-coding": { company: "zai", address: "https://coding.example/v4", billing: "plan" },
  zai: { company: "zai", address: "https://zai.example/v4" },
  openrouter: { company: "openrouter", address: "https://openrouter.example/v1" },
  opencode: { company: "opencode", address: "https://opencode.example/v1" },
  local: { company: "local", billing: "free" },
};
const offered: Readonly<Record<Provider, readonly string[]>> = {
  claude: ["claude-small", "claude-large"],
  anthropic: ["claude-small", "claude-large"],
  codex: [],
  openai: ["gpt-small"],
  agy: [],
  google: ["gemini-small"],
  grok: [],
  xai: ["grok-small"],
  openrouter: ["open/small", "open/large"],
  zai: ["glm-small"],
  "zai-coding": ["glm-small"],
  opencode: ["glm-small"],
  local: ["llama"],
};
const signInErrors = { missing: "cli_missing", signed_out: "cli_signed_out", pays_per_call: "cli_pays_per_call", overridden: "cli_overridden" } as const satisfies Partial<Record<Subscription["state"], ErrorCode>>;
/** An error as the core sends it. */
function refusal(code: ErrorCode): Error {
  return Object.assign(new Error(code), { code, detail: "" });
}

export const goodAnswer: TestAnswer = { model: "open/small", latency_ms: 1240, cost_usd: 0.0000123, cost_source: "provider" };

/** The core's AI models as the app sees them: what each connect, test and route leaves behind. `waits` tells if a kept resume was not read yet. */
export function fakeModels(waits: () => boolean) {
  const connected = new Map<Provider, NonNullable<KnownProvider["connection"]>>();
  const plans = new Map<Provider, Partial<Subscription>>();
  /** How the next tests of a provider end. With nothing here each one works at once, and "waits" leaves it to `end`. */
  const verdicts = new Map<Provider, ErrorCode | "waits">();
  /** The plans that are used up, whose calls go on for money. */
  const usedUp = new Set<Provider>();
  let routes: Route[] = kinds.map((kind) => ({ kind, provider: null, model: null }));
  let tests = 0;

  function providers(): Providers {
    const names = Object.keys(presets) as Provider[];
    return {
      prices_checked: "2026-12-24",
      providers: names.map((provider) => {
        const { company, address = null, sign_in, billing: usual = sign_in === undefined ? "per_call" : "plan", unsupported } = presets[provider];
        const billing = usedUp.has(provider) ? "per_call" : usual;
        const command = sign_in === undefined ? null : { sign_in, install_page: `https://${provider}.example/install`, most_at_once: 4 };
        const keys_page = address && `https://${provider}.example/keys`;
        return { provider, company, billing, is_supported: !unsupported, default_base_url: address, keys_page, command, connection: connected.get(provider) ?? null };
      }),
    };
  }

  function check(provider: Provider): Subscription {
    return { provider, state: "missing", account: null, plan: null, variable: null, ...plans.get(provider) };
  }

  function connect({ provider, key, base_url }: Input<"llm.providers.connect">): Providers {
    const { address = null, sign_in, unsupported } = presets[provider];
    const { state } = check(provider);
    if (unsupported) throw refusal("cli_unsupported");
    if (sign_in !== undefined && state !== "signed_in") throw refusal(signInErrors[state]);
    if (routes.every((route) => route.provider === null)) routeAll({ provider, model: null });
    connected.set(provider, { base_url: base_url || address, has_key: Boolean(key), key_hint: key ? `…${key.slice(-4)}` : null, fault: null, last_test: null });
    return providers();
  }

  /** A model on this computer has no default one, as in the core. */
  function routeAll({ provider, model }: Input<"llm.routes.set_all">): void {
    const next = model ?? (provider === "local" ? null : (offered[provider][0] ?? null));
    routes = kinds.map((kind) => ({ kind, provider, model: next }));
  }

  function disconnect(provider: Provider): Providers {
    connected.delete(provider);
    routes = routes.map((route) => (route.provider === provider ? { ...route, provider: null, model: null } : route));
    return providers();
  }

  function put(provider: Provider, last_test: LastTest): void {
    const connection = connected.get(provider);
    if (!connection) throw new Error(`${provider} is not connected`);
    const stands = connection.fault === "auth_failed" && last_test.state !== "succeeded" ? connection.fault : null;
    connected.set(provider, { ...connection, last_test, fault: stands ?? (last_test.error_code === "extra_usage_off" ? null : last_test.error_code) });
  }

  function test(provider: Provider): Operation {
    tests += 1;
    const id = `test-${tests}`;
    put(provider, { operation_id: id, state: "queued", error_code: null, answer: null });
    const verdict = verdicts.get(provider) ?? { ...goodAnswer, model: offered[provider][0] ?? "" };
    if (verdict !== "waits") end(provider, verdict);
    return {
      id,
      kind: "llm_test",
      state: "queued",
      requested_by: "user",
      created_at: 0,
      started_at: null,
      finished_at: null,
      error_code: null,
      progress: null,
      progress_note: null,
      retried_as: null,
      job_id: null,
      application_id: null,
      contact_id: null,
    };
  }

  function route({ kind, provider = null, model }: Input<"llm.routes.set">): void {
    const next = model ?? (provider && (offered[provider][0] ?? null));
    routes = routes.map((old) => (old.kind === kind ? { kind, provider, model: next } : old));
  }

  function end(provider: Provider, how: TestAnswer | ErrorCode) {
    const failed = typeof how === "string";
    const state = failed ? ("failed" as const) : ("succeeded" as const);
    const error_code = failed ? how : null;
    put(provider, { operation_id: `test-${tests}`, state, error_code, answer: failed ? null : how });
    if (!failed) routes = routes.map((route) => (route.provider === provider ? { ...route, model: route.model ?? how.model } : route));
    return { type: "operation.changed", id: `test-${tests}`, kind: "llm_test", state, error_code, progress: null, progress_note: null };
  }

  return {
    plans,
    verdicts,
    usedUp,
    /** Ends the last test of `provider`, and gives the event the core sends for it. */
    end,
    /** How the provider's last call in real work ended, and not in a test: null for an answer. */
    work(provider: Provider, fault: ErrorCode | null) {
      const connection = connected.get(provider);
      if (connection) connected.set(provider, { ...connection, fault });
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "llm.providers.list":
          return providers();
        case "llm.providers.connect":
          return connect(input as Input<"llm.providers.connect">);
        case "llm.providers.disconnect":
          return disconnect((input as Input<"llm.providers.disconnect">).provider);
        case "llm.providers.test":
          return test((input as Input<"llm.providers.test">).provider);
        case "llm.models.list":
          return { models: offered[(input as Input<"llm.models.list">).provider], checked: null };
        case "llm.subscriptions.check":
          return check((input as Input<"llm.subscriptions.check">).provider);
        case "llm.routes.set_all":
          routeAll(input as Input<"llm.routes.set_all">);
          return {};
        case "llm.routes.set":
          route(input as Input<"llm.routes.set">);
          return {};
        case "llm.routes.get":
          return { routes, resume_waits: waits() };
        default:
          return {};
      }
    },
  };
}
