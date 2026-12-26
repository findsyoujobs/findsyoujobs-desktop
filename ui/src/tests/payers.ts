import type { Connect } from "../api/types";
import type { FakeCore } from "./fakes";

type Payer = readonly [name: string, input: Connect | null, words: string];

/** Who can pay for a call, and what the app says about it beside a press. `atMost` is what the call likely costs at most. */
export function payers(atMost: string): readonly Payer[] {
  return [
    ["a key", { provider: "openai", key: "sk-test-key-WXYZ" }, `Each call likely costs less than ${atMost}.`],
    ["a plan", { provider: "claude" }, "Each call uses your plan. It costs extra only if the plan is used up and you turned on paid extra usage."],
    ["a model on this computer", { provider: "local" }, "Each call costs nothing."],
    ["a provider the app could not read", null, `On a plan, a call costs extra only if the plan is used up. If you pay for each call, it likely costs less than ${atMost}.`],
  ];
}

/** Gives all the work to the payer, or keeps the app from reading who that is. */
export async function pays(core: FakeCore, input: Connect | null): Promise<void> {
  core.models.plans.set("claude", { state: "signed_in" });
  if (input) await core.answer("dispatch", { name: "llm.providers.connect", input });
  else core.refusals.set("llm.providers.list", { code: "store_failed", detail: "the disk is full" });
}
