import type { Input } from "../api/client";
import type { Company, ErrorCode, Kind, KnownProvider, LastTest, Operation, Provider, Providers, Route, Routes, TestAnswer } from "../api/types";

const kinds: readonly Kind[] = ["score", "tailor", "cover", "research", "extract", "draft", "apply", "chat", "mail"];
type Preset = { company: Company; address: string | null };
const presets: Readonly<Record<Provider, Preset>> = {
  openrouter: { company: "openrouter", address: "https://openrouter.example/v1" },
  anthropic: { company: "anthropic", address: "https://anthropic.example" },
  openai: { company: "openai", address: "https://openai.example/v1" },
  google: { company: "google", address: "https://google.example" },
  xai: { company: "xai", address: "https://xai.example/v1" },
  zai: { company: "zai", address: "https://zai.example/v4" },
  "zai-coding": { company: "zai", address: "https://coding.example/v4" },
  opencode: { company: "opencode", address: "https://opencode.example/v1" },
  local: { company: "local", address: null },
};
const offered: Readonly<Record<Provider, readonly string[]>> = {
  openrouter: ["open/small", "open/large"],
  anthropic: ["claude-small", "claude-large"],
  openai: ["gpt-small"],
  google: ["gemini-small"],
  xai: ["grok-small"],
  zai: ["glm-small"],
  "zai-coding": ["glm-small"],
  opencode: ["glm-small"],
  local: ["llama"],
};
export const goodAnswer: TestAnswer = { model: "open/small", latency_ms: 1240, cost_usd: 0.0000123, cost_source: "provider" };

/** The core's AI models as the app sees them: what each connect, test and route leaves behind. */
export function fakeModels() {
  const connected = new Map<Provider, NonNullable<KnownProvider["connection"]>>();
  let routes: Route[] = kinds.map((kind) => ({ kind, provider: null, model: null }));
  let tests = 0;

  function providers(): Providers {
    const names = Object.keys(presets) as Provider[];
    return {
      prices_checked: "2026-12-24",
      providers: names.map((provider) => {
        const { company, address } = presets[provider];
        return { provider, company, billing: "per_call", default_base_url: address, keys_page: null, connection: connected.get(provider) ?? null };
      }),
    };
  }

  function connect({ provider, key, base_url }: Input<"llm.providers.connect">): Providers {
    const first = offered[provider][0] ?? null;
    if (connected.size === 0) routes = kinds.map((kind) => ({ kind, provider, model: first }));
    connected.set(provider, {
      base_url: base_url || (presets[provider].address ?? ""),
      has_key: Boolean(key),
      key_hint: key ? `…${key.slice(-4)}` : null,
      refused: false,
      last_test: null,
    });
    return providers();
  }

  function disconnect(provider: Provider): Providers {
    connected.delete(provider);
    routes = routes.map((route) => (route.provider === provider ? { ...route, provider: null, model: null } : route));
    return providers();
  }

  function put(provider: Provider, last_test: LastTest): void {
    const connection = connected.get(provider);
    if (!connection) throw new Error(`${provider} is not connected`);
    connected.set(provider, { ...connection, last_test });
  }

  function test(provider: Provider): Operation {
    tests += 1;
    const id = `test-${tests}`;
    put(provider, { operation_id: id, state: "queued", error_code: null, answer: null });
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

  function route({ kind, provider = null, model }: Input<"llm.routes.set">): Routes {
    const next = model ?? (provider && (offered[provider][0] ?? null));
    routes = routes.map((old) => (old.kind === kind ? { kind, provider, model: next } : old));
    return { routes, resume_waits: false };
  }

  return {
    /** Ends the last test of `provider`, and gives the event the core sends for it. */
    end(provider: Provider, how: TestAnswer | ErrorCode) {
      const failed = typeof how === "string";
      const state = failed ? ("failed" as const) : ("succeeded" as const);
      const error_code = failed ? how : null;
      put(provider, { operation_id: `test-${tests}`, state, error_code, answer: failed ? null : how });
      return { type: "operation.changed", id: `test-${tests}`, kind: "llm_test", state, error_code, progress: null, progress_note: null };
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
        case "llm.routes.get":
          return { routes, resume_waits: false };
        case "llm.routes.set":
          return route(input as Input<"llm.routes.set">);
        default:
          return {};
      }
    },
  };
}
