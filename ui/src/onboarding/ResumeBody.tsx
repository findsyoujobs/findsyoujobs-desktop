import { type ReactNode, useId, useSyncExternalStore } from "react";
import type { Resume } from "../api/types";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Check } from "../resume/Check";
import { Blocks, FileButton, FileCard, Page, Reading, savedWords, sizeWords, Text, Upload } from "../resume/MyResume";
import type { Editing, Read, ResumeState, ResumeStore } from "../resume/resume";
import { quiet } from "../settings/controls";
import type { ModelsState } from "../settings/models";
import type { Ready } from "../shell";

type Props = { shell: Ready; store: ResumeStore };
/** Tells if the user can go on, and the line beside the button that takes them. */
type Way = { isOpen: boolean; before?: string | undefined };

/** The model that reads a resume, or null if none is connected. It is unknown until the providers open. */
export function readerOf(models: ModelsState): string | null | undefined {
  return models.phase === "kept" ? (models.routes.find(({ kind }) => kind === "extract")?.model ?? null) : undefined;
}

/** What the AI model does with a new resume, and that the call can cost money. */
function readsIt(t: Translate, models: ModelsState): string | undefined {
  const reader = readerOf(models);
  if (reader === undefined) return t("resume.asks");
  return reader ? t("onboarding.then_reads", { model: reader }) : undefined;
}

export function wayOn(t: Translate, isFirstTime: boolean, { kept, work }: ResumeState, models: ModelsState): Way {
  if (kept.phase !== "kept") return { isOpen: false };
  const needsOne: Way = { isOpen: false, before: t("onboarding.needs_resume") };
  const withNew: Way = { isOpen: true, before: [isFirstTime ? t("onboarding.saves") : undefined, readsIt(t, models)].filter((line) => line !== undefined).join(" ") };
  switch (work?.phase) {
    case "reading":
      return { isOpen: false, before: t("onboarding.reading_resume") };
    case "read":
      return withNew;
    case "editing":
      if (work.markdown.trim() === "") return needsOne;
      return work.resume === null ? withNew : { isOpen: true };
    case undefined:
      return kept.resume === null ? needsOne : { isOpen: true };
  }
}

function ReadFile({ shell: { t, settings }, store, read, resume }: Props & { read: Read; resume: Resume | null }) {
  const { file, imported, saving } = read;
  return (
    <>
      <FileCard isRead name={file.name} line={sizeWords(settings.language, file)}>
        {!saving && resume !== null && (
          <button type="button" onClick={store.drop} className={quiet}>
            {t("resume.keep")}
          </button>
        )}
        {!saving && <FileButton words={t("resume.replace")} pick={store.pick} />}
      </FileCard>
      <Check t={t} markdown={imported.markdown} warnings={imported.warnings} />
      <Page short name={file.name} markdown={imported.markdown} />
    </>
  );
}

function KeptFile({ shell, store, resume }: Props & { resume: Resume }) {
  const { t } = shell;
  const name = t("nav.resume");
  return (
    <>
      <FileCard isRead name={resume.source_filename ?? name} line={savedWords(shell, resume)}>
        <button type="button" onClick={() => store.edit(resume)} className={quiet}>
          {t("resume.edit")}
        </button>
        <FileButton words={t("resume.replace")} pick={store.pick} />
      </FileCard>
      <Check t={t} markdown={resume.markdown} warnings={resume.warnings} />
      <Page short name={name} markdown={resume.markdown} />
    </>
  );
}

function EditedText({ shell, store, editing }: Props & { editing: Editing }) {
  const { t } = shell;
  const id = useId();
  const { check, saving } = editing;
  return (
    <>
      <div>
        <p className="text-[13px] font-semibold text-ink2">{t("resume.text")}</p>
        <p id={id} className="text-[12.5px] leading-[1.45] text-mute">
          {t("resume.takes")}
        </p>
      </div>
      <Text short shell={shell} store={store} editing={editing} describedBy={id} />
      {check && "error" in check && <Failure t={t} title={t("resume.unread", { file: t("nav.resume") })} error={check.error} />}
      {check && "imported" in check && <Check t={t} markdown={check.imported.markdown} warnings={check.imported.warnings} />}
      <button type="button" disabled={saving} onClick={store.drop} className={`${quiet} self-end`}>
        {t("resume.cancel")}
      </button>
    </>
  );
}

function OrPaste({ shell: { t }, store }: Props) {
  return (
    <>
      <p className="flex items-center gap-3 text-[12.5px] text-mute before:h-px before:flex-1 before:bg-line after:h-px after:flex-1 after:bg-line">{t("resume.or")}</p>
      <button type="button" onClick={() => store.edit(null)} className={`${quiet} self-center`}>
        {t("resume.paste")}
      </button>
    </>
  );
}

/** The user's resume in the open step. The step's own button saves what is on the screen, so nothing here does. */
export function ResumeBody({ shell, store }: Props): ReactNode {
  const { t } = shell;
  const { kept, work, unread } = useSyncExternalStore(store.subscribe, store.read);
  if (kept.phase === "loading") return <Blocks />;
  if (kept.phase === "unopened") {
    return <Failure t={t} title={t("resume.unopened")} error={kept.error} again={t("failed.retry")} retry={store.open} />;
  }
  const { resume } = kept;
  switch (work?.phase) {
    case "reading":
      return <Reading shell={shell} store={store} file={work.file} />;
    case "read":
      return (
        <>
          {unread && <Failure t={t} title={t("resume.unread", { file: unread.file.name })} error={unread.error} />}
          <ReadFile shell={shell} store={store} read={work} resume={resume} />
        </>
      );
    case "editing":
      return <EditedText shell={shell} store={store} editing={work} />;
    case undefined:
      return (
        <>
          {unread && <Failure t={t} title={t("resume.unread", { file: unread.file.name })} error={unread.error} again={t("resume.paste")} retry={() => store.edit(null)} />}
          {resume === null ? (
            <Upload short={unread !== undefined} shell={shell} store={store}>
              {unread === undefined && <OrPaste shell={shell} store={store} />}
            </Upload>
          ) : (
            <KeptFile shell={shell} store={store} resume={resume} />
          )}
        </>
      );
  }
}
