import type { Connect } from "../api/types";
import type { FakeCore } from "./fakes";

type Pays = { connects: Connect | null; allowsExtra?: boolean };
type Payer = readonly [name: string, pays: Pays, words: string];

/** Who can pay for a call, and what the app says about it beside a press. `atMost` is what the call likely costs at most. */
export function payers(atMost: string): readonly Payer[] {
  return [
    ["a key", { connects: { provider: "openai", key: "sk-test-key-WXYZ" } }, `Each call likely costs less than ${atMost}.`],
    ["a plan, and paid extra usage off", { connects: { provider: "claude" } }, "Each call uses your plan. If the plan is used up, the app stops the call, and a part of it can still cost extra."],
    ["a plan, and paid extra usage on", { connects: { provider: "claude" }, allowsExtra: true }, "Each call uses your plan. It costs extra only if the plan is used up."],
    ["a plan with a key", { connects: { provider: "zai-coding", key: "sk-test-key-WXYZ" } }, "Your plan covers each call."],
    ["a model on this computer", { connects: { provider: "local" } }, "Each call costs nothing."],
    ["a provider the app could not read", { connects: null }, `On a plan, a call costs extra only if the plan is used up. If you pay for each call, it likely costs less than ${atMost}.`],
  ];
}

/** Gives all the work to the payer, or keeps the app from reading who that is. */
export async function pays(core: FakeCore, { connects, allowsExtra = false }: Pays): Promise<void> {
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "settings.update", input: { extra_usage_allowed: allowsExtra } });
  if (connects) await core.answer("dispatch", { name: "llm.providers.connect", input: connects });
  else core.refusals.set("llm.providers.list", { code: "store_failed", detail: "the disk is full" });
}
