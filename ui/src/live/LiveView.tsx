import { useCallback, useSyncExternalStore } from "react";
import type { ApplicationsStore } from "../applications/tracker";
import { CodeCard, type Go } from "../applications/CodeCard";
import { Avatar } from "../Avatar";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import type { Ready } from "../shell";
import type { LiveStore } from "./store";

const bars = ["h-[15px] w-2/5 rounded-[7px]", "h-[11px] w-[72%] rounded-[6px]", "h-[34px] rounded-lg", "h-[34px] rounded-lg", "h-[34px] w-3/5 rounded-lg"];

function Skeleton() {
  return (
    <div className="absolute inset-0 flex flex-col gap-3 bg-panel p-[18px]">
      {bars.map((bar, at) => (
        <span key={at} className={`${bar} bg-fill`} />
      ))}
    </div>
  );
}

function Picture({ store, page }: { store: LiveStore; page: number }) {
  const watch = useCallback((canvas: HTMLCanvasElement) => store.watch(page, canvas), [store, page]);
  return <canvas ref={watch} className="size-full bg-white object-contain object-top" />;
}

/** The form that the app fills now for the application the user opened, as it stands in the app's own Chrome. */
export function LiveView({ shell, store, applications, go }: { shell: Ready; store: LiveStore; applications: ApplicationsStore; go: Go }) {
  const { t } = shell;
  const { pages, drawn, failed } = useSyncExternalStore(store.subscribe, store.read);
  const { opened, list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { form } = useSyncExternalStore(applications.sending.subscribe, applications.sending.read);
  const run = form.phase === "shown" && form.form.going === null ? form.form.runs[0] : undefined;
  const card = list.phase === "listed" ? list.cards.find(({ id }) => id === opened?.id) : undefined;
  const waits = form.phase === "shown" && form.form.code !== null;
  const page = pages.find(({ application_id }) => application_id === opened?.id);
  const isShown = page !== undefined && drawn === page.id;
  return (
    <main className="flex min-h-0 min-w-0 flex-col">
      <header className="flex min-h-16 shrink-0 items-center gap-2.5 border-b border-line px-4 py-3">
        {card && <Avatar company={card.company} size="live" />}
        <h1 className="min-w-0 flex-1 truncate text-[18px] font-extrabold tracking-[-0.01em]">{card && `${card.title}, ${card.company}`}</h1>
        {waits && (
          <p role="status" className="flex min-h-8 shrink-0 items-center gap-2 rounded-full bg-accSoft px-3 text-[13px] font-bold text-accText">
            <span className="size-2 rounded-full bg-acc" />
            {t("code.waiting")}
          </p>
        )}
      </header>
      <div className="flex min-h-0 flex-1 flex-col gap-3 p-3.5">
        <section aria-label={t("live.page")} aria-busy={!isShown && !run && failed === undefined} className={`relative min-h-0 flex-1 overflow-hidden rounded-xl bg-panel ${run ? "shadow-flat" : "shadow-glow"}`}>
          {page && <Picture key={page.id} store={store} page={page.id} />}
          {!isShown && !run && <Skeleton />}
          {run && (
            <div className="absolute inset-0 flex flex-col items-center justify-center gap-3 bg-panel p-6 text-center">
              <Casey width={96} />
              <p role="status" className="text-[15px] font-bold">{t(`sending.status.${run.status}`)}</p>
              <button type="button" onClick={() => go("applications")} className="h-9 rounded-[9px] bg-acc px-[15px] text-[13px] font-bold text-white">{t("discover.applied.open")}</button>
            </div>
          )}
          {failed && (
            <div className="absolute inset-0 bg-panel p-[18px]">
              <Failure t={t} title={t("live.failed")} error={failed.error} again={t("failed.retry")} retry={failed.retry} />
            </div>
          )}
        </section>
        {card && <CodeCard shell={shell} store={applications.sending} company={card.company} go={go} />}
      </div>
    </main>
  );
}
