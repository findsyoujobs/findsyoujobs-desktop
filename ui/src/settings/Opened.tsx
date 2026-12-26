import { type ReactNode, useSyncExternalStore } from "react";
import { Failure } from "../Failure";
import type { Ready } from "../shell";
import type { Kept, ModelsStore } from "./models";

type Props = { shell: Ready; store: ModelsStore; children: (kept: Kept) => ReactNode };

/** What `children` draws from the AI providers, once they are loaded. */
export function Opened({ shell: { t }, store, children }: Props) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") {
    return <Failure t={t} title={t("models.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  }
  return (
    <>
      {state.failed && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
      {children(state)}
    </>
  );
}
