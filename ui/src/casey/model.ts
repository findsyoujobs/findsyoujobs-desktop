import type { Hold, KnownProvider, Route } from "../api/types";
import { isRefused, type Kept, type ModelsState } from "../settings/models";

export function chatRoute({ routes }: Kept): Route | undefined {
  return routes.find(({ kind }) => kind === "chat");
}

/** How it stands with the model that answers for Casey. It is unknown until the app knows the providers. */
export type Answers = { state: "unknown" | "none" } | { state: "ready"; model: string } | { state: "refused"; model: string; known: KnownProvider };

export function answersOf(models: ModelsState): Answers {
  if (models.phase !== "kept") return { state: "unknown" };
  const route = chatRoute(models);
  if (!route?.model) return { state: "none" };
  const known = models.providers.find(({ provider }) => provider === route.provider);
  return known && isRefused(known) ? { state: "refused", model: route.model, known } : { state: "ready", model: route.model };
}

/** What stops Casey, in the words of the header. Nothing does while a turn runs: it tries a refused key again, and only the work of an earlier turn can wait. */
export function stoppedBy({ state }: Answers, hold: Hold | null | undefined, isRunning: boolean): "no_model" | "refused" | "limit" | "paused" | undefined {
  if (state === "none") return "no_model";
  if (isRunning) return undefined;
  if (!hold) return state === "refused" ? "refused" : undefined;
  if (hold.reason === "auth_failed") return "refused";
  return hold.reason === "spend_limit_day" || hold.reason === "spend_limit_month" ? "limit" : "paused";
}
