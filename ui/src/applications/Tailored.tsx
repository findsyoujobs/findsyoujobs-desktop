import { type MouseEvent, type ReactNode, useState, useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { ApplicationCard, ApplicationResume, Changes, FailedWriting, TailoredResume } from "../api/types";
import { Avatar } from "../Avatar";
import { Dialog } from "../Dialog";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { eachCost } from "../settings/cost";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";
import { CloseButton } from "./CloseButton";
import type { Edit, Reading, TailoredStore } from "./resumes";

const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-fill px-3 text-[13px] font-semibold disabled:opacity-50";
const strong = "min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white disabled:opacity-50";
const white = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-3 text-[13px] font-semibold shadow-flat";
const label = "text-[11.5px] font-bold tracking-[.08em] text-ink3 uppercase";

type Props = { shell: Ready; store: TailoredStore };

/** Where the resume of an application stands, with the way to it. */
export function ResumeRow({ shell: { t }, card, open }: { shell: Ready; card: ApplicationCard; open: (again?: boolean) => void }) {
  const isOld = card.resume === "out_of_date";
  return (
    <section aria-label={t("tailored.title")} className="flex shrink-0 flex-wrap items-center gap-3 rounded-xl bg-bg px-3.5 py-3">
      <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-accSoft text-accText">
        <Icon name="doc" size={18} />
      </span>
      <div className="min-w-0 flex-[1_1_200px]">
        <h3 className="text-[14px] font-bold">{t("tailored.title")}</h3>
        <p role="status" className={`text-[12.5px] ${isOld ? "font-semibold text-warnInk" : "text-ink3"}`}>{t(`tailored.state.${card.resume ?? "none"}`)}</p>
      </div>
      <button type="button" onClick={() => open()} className={isOld ? white : strong}>
        {t(card.resume === "ready" || isOld ? "tailored.read" : "tailored.open")}
      </button>
      {isOld && (
        <button type="button" onClick={() => open(true)} className={strong}>
          {t("tailored.again")}
        </button>
      )}
    </section>
  );
}

function List({ name, texts }: { name: string; texts: readonly ReactNode[] }) {
  if (texts.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <h4 className="text-[12.5px] font-bold">{name}</h4>
      <ul aria-label={name} className="flex list-disc flex-col gap-1.5 ps-4 text-[12.5px] leading-[1.45] text-ink2">
        {texts.map((text, at) => (
          <li key={at} dir="auto" className="wrap-anywhere">{text}</li>
        ))}
      </ul>
    </div>
  );
}

const plain = (text: string): string => text.replaceAll("**", "");

function WhatChanged({ shell: { t }, changes }: { shell: Ready; changes: Changes }) {
  const { added, moved_up, shortened, left_out } = changes;
  const same = [added, moved_up, shortened, left_out].every((some) => some.length === 0);
  return (
    <section aria-labelledby="changed" className="flex flex-col gap-3">
      <h3 id="changed" className={label}>{t("tailored.changed.title")}</h3>
      {added.length === 0 && <p className="flex items-start gap-2 text-[12.5px] leading-[1.45] font-semibold text-goodInk"><Icon name="check" size={15} />{t("tailored.changed.nothing_added")}</p>}
      {same && <p className="text-[12.5px] text-ink2">{t("tailored.changed.same")}</p>}
      <List name={t("tailored.changed.added")} texts={added.map(plain)} />
      <List name={t("tailored.changed.moved_up")} texts={moved_up.map(plain)} />
      <List
        name={t("tailored.changed.shortened")}
        texts={shortened.map(({ before, after }) => (
          <>
            <del className="block text-ink3">{plain(before)}</del>
            <ins className="block no-underline">{plain(after)}</ins>
          </>
        ))}
      />
      <List name={t("tailored.changed.left_out")} texts={left_out.map(plain)} />
    </section>
  );
}

function Facts({ shell, document }: { shell: Ready; document: TailoredResume }) {
  const { t, settings } = shell;
  const when = (at: number): string => new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(at);
  const cost = document.cost_usd === null ? t("tailored.cost_unknown") : dollars(settings.language, document.cost_usd);
  return (
    <aside tabIndex={0} aria-label={t("tailored.about")} className="flex w-[330px] shrink-0 flex-col gap-5 overflow-y-auto border-s border-line bg-panel p-5 outline-offset-[-2px]">
      <WhatChanged shell={shell} changes={document.changes} />
      {document.notes.length > 0 && (
        <section aria-labelledby="why" className="flex flex-col gap-2">
          <h3 id="why" className={label}>{t("tailored.notes")}</h3>
          {document.notes.map((note, at) => (
            <p key={at} dir="auto" className="text-[12.5px] leading-[1.45] text-ink2 wrap-anywhere">{note}</p>
          ))}
        </section>
      )}
      {document.guidance !== "" && (
        <section aria-labelledby="asked" className="flex flex-col gap-2">
          <h3 id="asked" className={label}>{t("tailored.asked")}</h3>
          <p dir="auto" className="text-[12.5px] leading-[1.45] text-ink2 wrap-anywhere">{document.guidance}</p>
        </section>
      )}
      <div className="flex flex-col gap-1 border-t border-line pt-3.5 text-[12px] text-ink3">
        <p>{t("tailored.written", { when: when(document.created_at) })}</p>
        {document.edited_at !== null && <p>{t("tailored.edited", { when: when(document.edited_at) })}</p>}
        <p className="wrap-anywhere">{`${document.model} · ${cost}`}</p>
      </div>
    </aside>
  );
}

/** The core escaped every tag of the text, so the HTML holds only the renderer's own. A link opens outside the app. */
function Page({ name, store, html }: { name: string; store: TailoredStore; html: string }) {
  function follow(event: MouseEvent<HTMLElement>): void {
    const link = event.target instanceof Element ? event.target.closest("a") : null;
    if (link === null) return;
    event.preventDefault();
    store.openLink(link.href);
  }
  return <article aria-label={name} onClick={follow} dangerouslySetInnerHTML={{ __html: html }} className="resume-page mx-auto w-full max-w-[794px] shrink-0 rounded-md bg-white px-[13mm] py-[14mm] shadow-cardSh" />;
}

function Editor({ shell: { t }, store, id, edit }: Props & { id: string; edit: Edit }) {
  return (
    <div className="flex min-h-0 flex-1 flex-col gap-3">
      {edit.error !== undefined && <Failure t={t} title={t("unsaved.title", { value: t("tailored.title") })} error={edit.error} />}
      <p className="text-[12.5px] text-ink2">{t("tailored.edit_hint")}</p>
      <textarea
        dir="auto"
        aria-label={t("tailored.text")}
        readOnly={edit.saving}
        value={edit.markdown}
        onChange={({ target }) => store.write(id, target.value)}
        className="min-h-[360px] flex-1 resize-none rounded-[14px] bg-panel px-6 py-5 font-mono text-[13px] leading-[1.6] shadow-cardSh outline-offset-[-2px]"
      />
    </div>
  );
}

function Guidance({ shell: { t }, cost, edited, start, write, close }: { shell: Ready; cost: string; edited: boolean; start: string; write: (guidance: string) => void; close: () => void }) {
  const [text, setText] = useState(start);
  return (
    <Dialog name={t("tailored.again")} panel="w-full max-w-[520px] rounded-[18px]" close={close}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          write(text.trim());
        }}
        className="flex flex-col gap-3 p-5"
      >
        <h2 className="text-[18px] font-extrabold">{t("tailored.again")}</h2>
        <label className="flex flex-col gap-2 text-[13.5px] font-semibold">
          {t("tailored.guidance")}
          <textarea
            dir={text === "" ? undefined : "auto"}
            maxLength={2000}
            placeholder={t("tailored.guidance_hint")}
            value={text}
            onChange={({ target }) => setText(target.value)}
            className="min-h-[110px] resize-none rounded-xl bg-bg px-[13px] py-[11px] text-[13.5px] leading-[1.5] font-medium placeholder:text-ink3"
          />
        </label>
        <p className="text-[12.5px] leading-[1.45] text-ink2">{t("tailored.only_yours")}</p>
        {edited && <p className="rounded-[10px] bg-warnSoft px-3 py-2 text-[12.5px] leading-[1.45] font-semibold text-warnInk">{t("tailored.edits_go")}</p>}
        <p className="text-[12.5px] leading-[1.45] text-ink2">{cost}</p>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={close} className={quiet}>{t("resume.cancel")}</button>
          <button type="submit" className={strong}>{t("tailored.write")}</button>
        </div>
      </form>
    </Dialog>
  );
}

function NotWritten({ shell: { t }, cost, failed, kept, again }: { shell: Ready; cost: string; failed: FailedWriting; kept: boolean; again: (() => void) | undefined }) {
  const error = failed.code === null ? undefined : new CoreError("documents.generate", failed.code, "");
  const line = failed.state === "interrupted" ? t("tailored.interrupted") : t("error.cancelled");
  return (
    <div className="flex shrink-0 flex-col gap-2">
      <Failure t={t} title={t(kept ? "tailored.not_replaced" : "tailored.not_written")} error={error} line={error === undefined ? line : undefined} again={t("failed.retry")} retry={again} cost={cost} />
      {failed.findings.length > 0 && (
        <div className="rounded-[14px] bg-panel px-4 py-3.5 shadow-flat">
          <List name={t("tailored.found")} texts={failed.findings.map(({ code, text }) => t(`tailored.finding.${code}`, { text: plain(text) }))} />
        </div>
      )}
    </div>
  );
}

function Notices({ shell, store, cost, reading, resume, ask }: Props & { cost: string; reading: Reading; resume: ApplicationResume; ask: () => void }) {
  const { t } = shell;
  const { document, writing, failed, refused } = resume;
  const act = reading.failed;
  return (
    <>
      {act !== undefined && <Failure t={t} title={t(`tailored.failed.${act.act}`)} error={act.error} again={t("failed.retry")} retry={act.retry} cost={act.act === "generate" ? cost : undefined} />}
      {writing !== null && (
        <div className="flex shrink-0 flex-wrap items-center gap-3 rounded-[14px] bg-accSoft px-4 py-3">
          <p role="status" className="min-w-0 flex-[1_1_240px] text-[13.5px] font-semibold text-accText">
            {writing.waits_for === null ? t(document === null ? "tailored.writing" : "tailored.writing_again") : joined(because(shell, writing.waits_for), goesOn(shell, writing.waits_for))}
          </p>
          <button type="button" onClick={() => store.stop(writing.operation_id)} className="min-h-[34px] rounded-[9px] bg-panel px-3 text-[13px] font-semibold shadow-flat">{t("discover.score.stop")}</button>
        </div>
      )}
      {failed !== null && (
        <NotWritten shell={shell} cost={cost} failed={failed} kept={document !== null} again={refused === null ? () => store.generate(resume.application_id, failed.guidance) : undefined} />
      )}
      {document === null && writing === null && failed === null && refused === null && (
        <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
          <p className="text-[15px] font-extrabold">{t("tailored.state.none")}</p>
          <button type="button" onClick={ask} className={strong}>{t("tailored.write")}</button>
        </div>
      )}
      {refused !== null && writing === null && (
        <p className="rounded-[10px] bg-fill px-3.5 py-2.5 text-[13px] leading-[1.45]">
          {t("tailored.refused")} {t(`error.${refused}`)}
        </p>
      )}
      {document?.is_out_of_date === true && <p className="rounded-[10px] bg-warnSoft px-3.5 py-2.5 text-[13px] leading-[1.45] font-semibold text-warnInk">{t("tailored.out_of_date")}</p>}
      {reading.exported !== undefined && (
        <p role="status" className="rounded-[10px] bg-goodSoft px-3.5 py-2.5 text-[13px] leading-[1.45] font-semibold text-goodInk wrap-anywhere">{t("tailored.exported", { file: reading.exported })}</p>
      )}
    </>
  );
}

function Tools({ shell: { t }, store, reading, resume, document, edit, ask }: Props & { reading: Reading; resume: ApplicationResume; document: TailoredResume; edit: Edit | undefined; ask: () => void }) {
  const id = resume.application_id;
  if (edit !== undefined) {
    const nothingToSave = edit.markdown === document.markdown || edit.markdown.trim() === "";
    return (
      <>
        <button type="button" disabled={edit.saving} onClick={() => store.drop(id)} className={quiet}>{t("resume.cancel")}</button>
        <button type="button" disabled={edit.saving || nothingToSave} onClick={() => store.save(id)} className={strong}>{t("resume.save")}</button>
      </>
    );
  }
  const isBusy = resume.writing !== null;
  return (
    <>
      <button type="button" disabled={isBusy} onClick={() => store.edit(id, document)} className={quiet}>{t("resume.edit")}</button>
      <button type="button" disabled={isBusy || resume.refused !== null} onClick={ask} className={quiet}>{t("tailored.again")}</button>
      <button type="button" disabled={reading.exporting} onClick={() => store.exportPdf(document.id)} className={strong}>{t(reading.exporting ? "tailored.exporting" : "tailored.export")}</button>
    </>
  );
}

/** The resume of 1 application, as the PDF shows it, with what the app did to it. */
export function TailoredDialog({ shell, store, models, reading }: Props & { models: ModelsStore; reading: Reading }) {
  const { t } = shell;
  const cost = joined(t("tailored.cost"), eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "tailor"));
  const [asking, setAsking] = useState(reading.again);
  const { edits } = useSyncExternalStore(store.subscribe, store.read);
  const { card, detail } = reading;
  const edit = edits.get(card.id);
  const resume = detail.phase === "shown" ? detail.resume : undefined;
  const document = resume?.document ?? undefined;
  const ask = (): void => setAsking(true);
  return (
    <>
      <Dialog name={t("tailored.title")} panel="h-full w-full max-w-[1200px] rounded-[18px]" close={store.close}>
        <div className="flex flex-wrap items-center gap-2.5 border-b border-line py-4 ps-5 pe-3.5">
          <Avatar company={card.company} size="detail" />
          <div className="min-w-0 flex-[1_1_220px]">
            <h2 className="text-[19px] font-extrabold tracking-[-0.01em]">{t("tailored.title")}</h2>
            <p dir="auto" className="mt-0.5 text-[12.5px] text-ink3 wrap-anywhere">{`${card.title} · ${card.company}`}</p>
          </div>
          {resume !== undefined && document !== undefined && <Tools shell={shell} store={store} reading={reading} resume={resume} document={document} edit={edit} ask={ask} />}
          <CloseButton words={t("applications.detail.close")} close={store.close} />
        </div>
        <div aria-busy={detail.phase === "loading"} className="flex min-h-0 flex-1">
          <div tabIndex={0} role="group" aria-label={t("tailored.title")} className="flex min-w-0 flex-1 flex-col gap-3 overflow-y-auto bg-bg p-5 outline-offset-[-2px]">
            {detail.phase === "unopened" && <Failure t={t} title={t("tailored.unopened")} error={detail.error} again={t("failed.retry")} retry={() => store.open(card)} />}
            {resume !== undefined && <Notices shell={shell} store={store} cost={cost} reading={reading} resume={resume} ask={ask} />}
            {document !== undefined && edit !== undefined && <Editor shell={shell} store={store} id={card.id} edit={edit} />}
            {document !== undefined && edit === undefined && <Page name={t("tailored.preview")} store={store} html={document.html} />}
          </div>
          {document !== undefined && <Facts shell={shell} document={document} />}
        </div>
      </Dialog>
      {asking && resume !== undefined && (
        <Guidance
          shell={shell}
          cost={cost}
          edited={document !== undefined && document.edited_at !== null}
          start={document?.guidance ?? ""}
          close={() => setAsking(false)}
          write={(guidance) => {
            setAsking(false);
            store.generate(card.id, guidance);
          }}
        />
      )}
    </>
  );
}
