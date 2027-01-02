import { useCallback, useSyncExternalStore } from "react";
import type { Application, ApplicationForm } from "../api/types";
import { Finish, GoesOut } from "../applications/Sending";
import { Guidance, NotWritten } from "../applications/Tailored";
import type { ApplicationsStore } from "../applications/tracker";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { intoView } from "../settings/controls";
import { eachCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";

type Props = { shell: Ready; store: ApplicationsStore; models: ModelsStore; application: Application };
type Press = { name: string; isStrong: boolean };

const sheet = "flex flex-col gap-3 rounded-xl bg-panel p-3 shadow-cardSh";

/** A sheet that is higher than the list shows its end, because its buttons stand there. */
function opened(what: HTMLElement | null): void {
  intoView(what);
  intoView([...(what?.querySelectorAll("button") ?? [])].at(-1) ?? null);
}

function look(isStrong: boolean): string {
  return `min-h-9 rounded-[9px] px-3.5 text-13 font-bold ${isStrong ? "bg-acc text-white" : "bg-fill"}`;
}

/** Shuts what a step shows once the step goes, so nothing of it stands over the next screen. */
function useShut({ sending, tailored }: ApplicationsStore): () => () => void {
  return useCallback(() => () => {
    sending.review(false);
    tailored.close();
  }, [sending, tailored]);
}

/** What a new version of the resume should do differently, and the button that writes it. */
function Writing({ shell, store: { tailored: store }, models, application: { card } }: Props) {
  const { t } = shell;
  const cost = joined(t("models.few_calls"), eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "tailor"));
  const { reading } = useSyncExternalStore(store.subscribe, store.read);
  if (reading === undefined) return null;
  const { detail, failed } = reading;
  const resume = detail.phase === "shown" ? detail.resume : undefined;
  return (
    <div aria-busy={detail.phase === "loading"} className={sheet}>
      {detail.phase === "unopened" && <Failure t={t} title={t("tailored.unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.open(card, true)} />}
      {failed && <Failure t={t} title={t(`tailored.failed.${failed.act}`)} error={failed.error} again={t("failed.retry")} retry={failed.retry} cost={cost} />}
      {resume?.failed && <NotWritten shell={shell} cost={cost} failed={resume.failed} kept={resume.document !== null} again={undefined} />}
      {resume?.refused && <p className="text-13 leading-1.45">{t("tailored.refused")} {t(`error.${resume.refused}`)}</p>}
      {resume && resume.refused === null && resume.writing === null && (
        <div ref={opened}>
          <Guidance
            shell={shell}
            name={t(resume.document === null ? "tailored.write" : "tailored.again")}
            cost={cost}
            edited={resume.document !== null && resume.document.edited_at !== null}
            start={resume.failed?.guidance ?? resume.document?.guidance ?? ""}
            close={store.close}
            write={(guidance) => store.generate(card.id, guidance)}
          />
        </div>
      )}
    </div>
  );
}

/** Writes the resume of an application. */
export function WriteIt({ name, isStrong, ...what }: Props & Press) {
  const { tailored } = what.store;
  const { reading } = useSyncExternalStore(tailored.subscribe, tailored.read);
  return (
    <div ref={useShut(what.store)} className="mt-2">
      {reading ? <Writing {...what} /> : <button type="button" onClick={() => tailored.open(what.application.card, true)} className={look(isStrong)}>{name}</button>}
    </div>
  );
}

/** Sends the form of an application, and first says what goes out and to whom. */
export function SendIt({ name, isStrong, form: { refused }, ...what }: Props & Press & { form: ApplicationForm }) {
  const { shell, store: { sending, tailored }, models, application: { card, url } } = what;
  const { t } = shell;
  const cost = joined(t("sending.calls"), eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "apply"));
  const { isReviewing } = useSyncExternalStore(sending.subscribe, sending.read);
  const { reading } = useSyncExternalStore(tailored.subscribe, tailored.read);
  const shut = useShut(what.store);
  if (refused !== null) return <p className="mt-2 text-13 leading-1.45">{t(`error.${refused}`)}</p>;
  return (
    <div ref={shut} className="mt-2">
      {reading && <Writing {...what} />}
      {!reading && isReviewing && (
        <section ref={opened} aria-label={t("sending.review.title")} className={sheet}>
          <h2 className="text-13.5 font-bold">{t("sending.review.title")}</h2>
          <GoesOut shell={shell} cost={cost} card={card} url={url} again={() => tailored.open(card, true)} send={sending.start} close={() => sending.review(false)} />
        </section>
      )}
      {!reading && !isReviewing && <Hint words={t("sending.start_tip")}>{(hint) => <button type="button" aria-describedby={hint} onClick={() => sending.review(true)} className={look(isStrong)}>{name}</button>}</Hint>}
    </div>
  );
}

/** What the candidate does for a form that the app does not go on with by itself. */
export function FinishIt({ shell, store, application: { card, url }, form }: Pick<Props, "shell" | "store" | "application"> & { form: ApplicationForm }) {
  return <div className="mt-2 flex flex-wrap gap-2 empty:hidden"><Finish shell={shell} board={store} card={card} form={form} url={url} /></div>;
}
