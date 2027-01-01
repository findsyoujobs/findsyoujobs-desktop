import type { Connect } from "../api/types";
import type { FakeCore } from "./fakes";

type Pays = { connects: Connect | null; allowsExtra?: boolean };
type Payer = readonly [name: string, pays: Pays, words: string];

/** Who can pay for a call, and what the app says about it beside a press. `atMost` is what the call likely costs at most. */
export function payers(atMost: string): readonly Payer[] {
  return [
    ["a key", { connects: { provider: "openai", key: "sk-test-key-WXYZ" } }, `Each call likely costs less than ${atMost}.`],
    ["a plan, and paid extra usage off", { connects: { provider: "claude" } }, "On your plan. Can cost extra once the plan is used up."],
    ["a plan, and paid extra usage on", { connects: { provider: "claude" }, allowsExtra: true }, "On your plan. Costs extra once the plan is used up."],
    ["a plan with a key", { connects: { provider: "zai-coding", key: "sk-test-key-WXYZ" } }, "Your plan covers each call."],
    ["a model on this computer", { connects: { provider: "local" } }, "Each call costs nothing."],
    ["a provider the app could not read", { connects: null }, `Each call likely costs less than ${atMost}, or runs on your plan.`],
  ];
}

/** Gives all the work to the payer, or keeps the app from reading who that is. */
export async function pays(core: FakeCore, { connects, allowsExtra = false }: Pays): Promise<void> {
  core.models.plans.set("claude", { state: "signed_in" });
  await core.answer("dispatch", { name: "settings.update", input: { extra_usage_allowed: allowsExtra } });
  if (connects) await core.answer("dispatch", { name: "llm.providers.connect", input: connects });
  else core.refusals.set("llm.providers.list", { code: "store_failed", detail: "the disk is full" });
}
