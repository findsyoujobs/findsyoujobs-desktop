import { type ReactNode, useSyncExternalStore } from "react";
import type { Resume } from "../api/types";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { Markdown } from "./Markdown";
import type { Read, ResumeStore } from "./resume";

const formats = ["Markdown", "TXT"];
const quiet = "min-h-[34px] rounded-[9px] bg-panel px-[13px] text-[13px] font-semibold shadow-flat";

type Props = { shell: Ready; store: ResumeStore };

function FileButton({ words, primary, pick }: { words: string; primary?: boolean; pick: (file: File) => void }) {
  return (
    <label
      className={`relative inline-flex shrink-0 items-center overflow-hidden outline-offset-2 outline-acc has-focus-visible:outline-2 ${
        primary ? "min-h-10 rounded-[10px] bg-acc px-5 text-[14px] font-bold text-white" : quiet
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

function Upload({ shell: { t, settings }, store }: Props) {
  const either = new Intl.ListFormat(settings.language, { type: "disjunction" }).format(formats);
  const size = new Intl.NumberFormat(settings.language, { style: "unit", unit: "megabyte" }).format(20);
  return (
    <>
      <div className="flex min-h-[250px] flex-col items-center justify-center gap-2.5 rounded-2xl border-[1.5px] border-dashed border-ring bg-listBg px-5 text-center">
        <span className="grid size-[52px] place-items-center rounded-full bg-accSoft text-accText">
          <Icon name="upload" size={24} />
        </span>
        <h2 className="text-[16px] font-extrabold">{t("resume.upload")}</h2>
        <p className="text-[12.5px] text-mute">{t("resume.limits", { formats: either, size })}</p>
        <FileButton primary words={t("resume.choose")} pick={store.pick} />
      </div>
      <p className="flex items-center justify-center gap-2 text-[12.5px] text-mute">
        <Icon name="lock" size={14} />
        {t("resume.local")}
      </p>
    </>
  );
}

function Reading({ shell: { t, settings }, store, file }: Props & { file: File }) {
  const size = new Intl.NumberFormat(settings.language, { style: "unit", unit: "kilobyte", maximumFractionDigits: 0 });
  return (
    <div className="flex items-center gap-3 rounded-[14px] bg-listBg px-4 py-3.5 shadow-flat">
      <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-fill text-ink2">
        <Icon name="doc" size={18} />
      </span>
      <div role="status" className="min-w-0 flex-1">
        <p dir="auto" className="truncate text-[14px] font-bold">{file.name}</p>
        <p className="text-[12.5px] text-mute">{`${size.format(Math.ceil(file.size / 1024))} · ${t("resume.reading")}`}</p>
      </div>
      <button type="button" onClick={store.drop} className={quiet}>
        {t("resume.cancel")}
      </button>
    </div>
  );
}

function Page({ name, markdown }: { name: string; markdown: string }) {
  return (
    <article
      dir="auto"
      aria-label={name}
      className="flex shrink-0 flex-col gap-2 rounded-[14px] bg-panel px-10 py-[34px] text-[13px] leading-[1.55] wrap-anywhere text-ink2 shadow-cardSh [&_:is(h2,h4,strong)]:text-ink"
    >
      <Markdown text={markdown} />
    </article>
  );
}

function Replacement({ shell: { t }, store, read, resume }: Props & { read: Read; resume: Resume }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-[14px] bg-accSoft px-4 py-3.5">
      <div role="status" className="min-w-0 flex-[1_1_260px]">
        <h2 className="text-[14px] font-extrabold">{t("resume.read", { file: read.file.name })}</h2>
        <p className="text-[12.5px] text-ink2">{t("resume.replaces", { version: resume.version })}</p>
      </div>
      <button type="button" onClick={store.drop} className={quiet}>
        {t("resume.keep")}
      </button>
      <button
        type="button"
        disabled={read.saving}
        onClick={() => store.use(read)}
        className="min-h-[34px] rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white"
      >
        {t("resume.use")}
      </button>
    </div>
  );
}

function KeptPage({ shell: { t, settings }, resume }: { shell: Ready; resume: Resume }) {
  const saved = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeStyle: "short" }).format(resume.updated_at);
  const facts = [t("resume.version", { version: resume.version }), saved, resume.source_filename];
  return (
    <>
      <p className="text-[12px] text-mute">{facts.filter((fact) => fact !== null).join(" · ")}</p>
      <Page name={t("nav.resume")} markdown={resume.markdown} />
    </>
  );
}

function ReadPage({ shell, store, read, resume }: Props & { read: Read; resume: Resume | null }) {
  const { t } = shell;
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
      {resume !== null && <Replacement shell={shell} store={store} read={read} resume={resume} />}
      <Page name={read.file.name} markdown={read.imported.markdown} />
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

function shown({ shell, store }: Props, state: ReturnType<ResumeStore["read"]>): ReactNode {
  const { t } = shell;
  const { kept, picked } = state;
  switch (kept.phase) {
    case "loading":
      return <Blocks />;
    case "unopened":
      return <Failure t={t} title={t("resume.unopened")} error={kept.error} again={t("failed.retry")} retry={store.open} />;
    case "kept": {
      if (picked?.phase === "reading") return <Reading shell={shell} store={store} file={picked.file} />;
      if (picked?.phase === "read") return <ReadPage shell={shell} store={store} read={picked} resume={kept.resume} />;
      return (
        <>
          {picked && <Failure t={t} title={t("resume.unread", { file: picked.file.name })} error={picked.error} />}
          {kept.resume === null ? <Upload shell={shell} store={store} /> : <KeptPage shell={shell} resume={kept.resume} />}
        </>
      );
    }
  }
}

export function MyResume(props: Props) {
  const { shell, store } = props;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const { kept, picked } = state;
  const pageShows = kept.phase === "kept" && picked?.phase !== "reading" && (kept.resume !== null || picked?.phase === "read");
  return (
    <main aria-busy={kept.phase === "loading"} className="flex min-h-0 flex-col">
      <div className="flex min-h-[52px] items-start justify-between gap-4 px-7 pt-[18px]">
        <h1 className="text-[26px] font-extrabold tracking-[-0.02em]">{shell.t("nav.resume")}</h1>
        {pageShows && <FileButton words={shell.t("resume.import")} pick={store.pick} />}
      </div>
      <div className="flex min-h-0 max-w-[976px] flex-1 flex-col gap-4 overflow-y-auto px-7 pt-4 pb-[26px]">{shown(props, state)}</div>
    </main>
  );
}
