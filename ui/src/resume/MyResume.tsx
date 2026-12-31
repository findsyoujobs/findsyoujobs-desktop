import { type ReactNode, useSyncExternalStore } from "react";
import type { Language, Resume } from "../api/types";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { pageQuiet, pageStrong, quiet, stepQuiet } from "../settings/controls";
import { readCost } from "../settings/cost";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { Check } from "./Check";
import { Markdown } from "./Markdown";
import { type Editing, isChanged, type Read, type ResumeState, type ResumeStore } from "./resume";

const formats = ["PDF", "DOCX", "ODT", "Markdown", "TXT"];

type Props = { shell: Ready; store: ResumeStore };

/** The kinds of file the app reads, as a list in the user's language. */
export function fileKinds(language: Language): string {
  return new Intl.ListFormat(language, { type: "disjunction" }).format(formats);
}

export function FileButton({ words, primary, pick }: { words: string; primary?: boolean; pick: (file: File) => void }) {
  return (
    <label
      className={`relative inline-flex shrink-0 items-center overflow-hidden outline-offset-2 outline-acc has-focus-visible:outline-2 ${
        primary ? "min-h-10 rounded-[10px] bg-acc px-5 text-14 font-bold text-white" : stepQuiet
      }`}
    >
      {words}
      <input
        type="file"
        onChange={({ target }) => {
          const [file] = target.files ?? [];
          if (file) pick(file);
          target.value = "";
        }}
        className="absolute inset-0 opacity-0"
      />
    </label>
  );
}

/** Asks for a resume file. `children` are the other ways to give one. */
export function Upload({ shell: { t, settings }, store, short = false, children }: Props & { short?: boolean; children?: ReactNode }) {
  const size = new Intl.NumberFormat(settings.language, { style: "unit", unit: "megabyte" }).format(20);
  return (
    <>
      <div className={`flex flex-col items-center justify-center gap-2.5 rounded-2xl border-[1.5px] border-dashed border-ringStrong bg-listBg px-5 text-center ${short ? "min-h-[200px]" : "min-h-[250px]"}`}>
        <span className="grid size-[52px] place-items-center rounded-full bg-accSoft text-accText">
          <Icon name="upload" size={24} />
        </span>
        <h2 className="text-16 font-bold">{t("resume.upload")}</h2>
        <p className="text-12.5 text-ink3">{t("resume.limits", { formats: fileKinds(settings.language), size })}</p>
        <FileButton primary words={t("resume.choose")} pick={store.pick} />
      </div>
      {children}
      <p className="flex items-center justify-center gap-2 text-12.5 text-ink3">
        <Icon name="lock" size={14} />
        {t("resume.local")}
      </p>
    </>
  );
}

export function sizeWords(language: Language, file: File): string {
  return new Intl.NumberFormat(language, { style: "unit", unit: "kilobyte", maximumFractionDigits: 0 }).format(Math.ceil(file.size / 1024));
}

/** A resume file by its name, with a line on it. `isRead` marks the one the app has read. */
export function FileCard({ name, line, isRead = false, children }: { name: string; line: string; isRead?: boolean; children: ReactNode }) {
  return (
    <div className="flex items-center gap-3 rounded-[14px] bg-listBg px-4 py-3.5 shadow-flat">
      <span className={`grid size-9 shrink-0 place-items-center rounded-[9px] ${isRead ? "bg-goodSoft text-goodInk" : "bg-fill text-ink2"}`}>
        <Icon name="doc" size={18} />
      </span>
      <div role="status" className="min-w-0 flex-1">
        <p dir="auto" className="truncate text-14 font-bold">{name}</p>
        <p className="text-12.5 text-ink3">{line}</p>
      </div>
      {children}
    </div>
  );
}

export function Reading({ shell: { t, settings }, store, file }: Props & { file: File }) {
  return (
    <FileCard name={file.name} line={`${sizeWords(settings.language, file)} · ${t("resume.reading")}`}>
      <button type="button" onClick={store.drop} className={stepQuiet}>
        {t("resume.cancel")}
      </button>
    </FileCard>
  );
}

/** The resume as a page. It takes the focus, so the arrow keys scroll it. */
export function Page({ name, markdown }: { name: string; markdown: string }) {
  return (
    <article
      dir="auto"
      aria-label={name}
      tabIndex={0}
      className="flex shrink-0 flex-col gap-2 rounded-[14px] bg-panel text-13 leading-1.55 wrap-anywhere text-ink2 shadow-cardSh [&_:is(h2,h4,strong)]:text-ink [&_h2]:uppercase px-10 py-[34px]"
    >
      <Markdown text={markdown} />
    </article>
  );
}

function Found({ shell, store, read, resume }: Props & { read: Read; resume: Resume | null }) {
  const { t } = shell;
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-[14px] bg-accSoft px-4 py-3.5">
      <div role="status" className="min-w-0 flex-[1_1_260px]">
        <h2 className="text-14 font-extrabold wrap-anywhere">{t("resume.read", { file: read.file.name })}</h2>
        <p className="text-12.5 text-ink2">{resume === null ? t("resume.unkept") : t("resume.replaces", { version: resume.version })}</p>
        <p className="text-12.5 text-ink2">{joined(t("resume.asks"), readCost(shell, undefined))}</p>
      </div>
      <button type="button" disabled={read.saving} onClick={store.drop} className={pageQuiet}>
        {t(resume === null ? "resume.cancel" : "resume.keep")}
      </button>
      <button type="button" disabled={read.saving} onClick={() => store.use(read)} className={pageStrong}>
        {t("resume.use")}
      </button>
    </div>
  );
}

function ReadPage({ shell, store, read, resume }: Props & { read: Read; resume: Resume | null }) {
  const { t } = shell;
  const { markdown, warnings } = read.imported;
  return (
    <>
      {read.error !== undefined && (
        <Failure
          t={t}
          title={t("unsaved.title", { value: read.file.name })}
          error={read.error}
          again={t("unsaved.retry")}
          retry={() => store.use(read)}
        />
      )}
      <Found shell={shell} store={store} read={read} resume={resume} />
      <Check t={t} markdown={markdown} warnings={warnings} />
      <Page name={read.file.name} markdown={markdown} />
    </>
  );
}

/** The version of a kept resume and when the app saved it. */
export function savedWords({ t, settings }: Ready, { version, updated_at }: Resume): string {
  const saved = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(updated_at);
  return `${t("resume.version", { version })} · ${saved}`;
}

function KeptPage({ shell, store, resume }: Props & { resume: Resume }) {
  const { t } = shell;
  const facts = [savedWords(shell, resume), resume.source_filename];
  return (
    <>
      <Check t={t} markdown={resume.markdown} warnings={resume.warnings} />
      <div className="flex items-center gap-3">
        <p className="min-w-0 flex-1 text-12 leading-1.45 wrap-anywhere text-ink3">{facts.filter((fact) => fact !== null).join(" · ")}</p>
        <button type="button" onClick={() => store.edit(resume)} className={quiet}>
          {t("resume.edit")}
        </button>
      </div>
      <Page name={t("nav.resume")} markdown={resume.markdown} />
    </>
  );
}

/** The box with the text. A `short` one leaves room for what follows it. */
export function Text({ shell: { t }, store, editing, short = false, describedBy }: Props & { editing: Editing; short?: boolean; describedBy?: string }) {
  return (
    <textarea
      autoFocus
      dir="auto"
      aria-label={t("resume.text")}
      aria-describedby={describedBy}
      readOnly={editing.saving}
      value={editing.markdown}
      onChange={({ target }) => store.write(editing, target.value)}
      className={`flex-1 resize-none rounded-[14px] bg-panel px-6 py-5 font-mono text-13 leading-1.6 shadow-cardSh outline-offset-[-2px] ${short ? "min-h-[180px]" : "min-h-[360px]"}`}
    />
  );
}

function Editor({ shell, store, editing }: Props & { editing: Editing }) {
  const { t } = shell;
  const { markdown, saving, error } = editing;
  const nothingToSave = !isChanged(editing) || markdown.trim() === "";
  return (
    <>
      {error !== undefined && <Failure t={t} title={t("unsaved.title", { value: t("nav.resume") })} error={error} />}
      <div className="flex items-center justify-end gap-3">
        <button type="button" disabled={saving} onClick={store.drop} className={pageQuiet}>
          {t("resume.cancel")}
        </button>
        <button type="button" disabled={saving || nothingToSave} onClick={() => store.save(editing)} className={pageStrong}>
          {t("resume.save")}
        </button>
      </div>
      <Text shell={shell} store={store} editing={editing} />
    </>
  );
}

/** What My resume shows while it has nothing to show: the same blocks the app shows at launch. */
export function Blocks() {
  return (
    <>
      <div className="h-[132px] shrink-0 rounded-2xl bg-fill" />
      <div className="h-[92px] shrink-0 rounded-2xl bg-fill" />
    </>
  );
}

/** The kept resume, or the file on its way to it. */
function ResumeWork({ shell, store }: Props): ReactNode {
  const { t } = shell;
  const { kept, work, unread } = useSyncExternalStore(store.subscribe, store.read);
  if (kept.phase === "loading") return <Blocks />;
  if (kept.phase === "unopened") {
    return <Failure t={t} title={t("resume.unopened")} error={kept.error} again={t("failed.retry")} retry={store.open} />;
  }
  const failure = unread && <Failure t={t} title={t("resume.unread", { file: unread.file.name })} error={unread.error} />;
  switch (work?.phase) {
    case "reading":
      return <Reading shell={shell} store={store} file={work.file} />;
    case "read":
      return (
        <>
          {failure}
          <ReadPage shell={shell} store={store} read={work} resume={kept.resume} />
        </>
      );
    case "editing":
      return <Editor shell={shell} store={store} editing={work} />;
    case undefined:
      return (
        <>
          {failure}
          {kept.resume === null ? <Upload shell={shell} store={store} /> : <KeptPage shell={shell} store={store} resume={kept.resume} />}
        </>
      );
  }
}

function takesAFile({ kept, work }: ResumeState): boolean {
  if (kept.phase !== "kept") return false;
  if (work?.phase === "read") return !work.saving;
  return kept.resume !== null && work === undefined;
}

/** The button that picks another file, while the app can take one. */
function ImportFile({ shell, store }: Props) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  return takesAFile(state) && <FileButton words={shell.t("resume.import")} pick={store.pick} />;
}

export function MyResume(props: Props) {
  const { shell, store } = props;
  const { kept } = useSyncExternalStore(store.subscribe, store.read);
  return (
    <main aria-busy={kept.phase === "loading"} className="flex min-h-0 flex-col">
      <div className="flex min-h-[52px] items-start justify-between gap-4 px-7 pt-[18px]">
        <h1 className="text-26 font-extrabold tracking-title">{shell.t("nav.resume")}</h1>
        <ImportFile {...props} />
      </div>
      <div className="flex min-h-0 max-w-[976px] flex-1 scroll-pane flex-col gap-4 ps-7 pe-[18px] pt-4 pb-[26px]">
        <ResumeWork {...props} />
      </div>
    </main>
  );
}
