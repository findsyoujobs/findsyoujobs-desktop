import { type ReactNode, useId, useState, useSyncExternalStore } from "react";
import type { Language, Settings } from "../api/types";
import { Casey } from "../Casey";
import { computersCountry, countryName } from "../countries";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { languages, type Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import { sendReady } from "../ready";
import { fileKinds } from "../resume/MyResume";
import type { ResumeState, ResumeStore } from "../resume/resume";
import { fixWords, Providers, whyNot } from "../settings/Providers";
import { quiet } from "../settings/controls";
import { CountrySelect, LanguageSelect } from "../settings/General";
import { type ModelsState, type ModelsStore, pickOf, readerOf, works } from "../settings/models";
import { NotSaved } from "../settings/NotSaved";
import type { Ready } from "../shell";
import type { UsageStore } from "../usage/store";
import type { WantedStore } from "../wanted/store";
import { Wanted } from "../wanted/Wanted";
import { Wordmark } from "../Wordmark";
import { ResumeBody, wayOn } from "./ResumeBody";
import { type Going, isPast, type OnboardingStore, type OpenStep, steps } from "./store";

type Stores = { onboarding: OnboardingStore; models: ModelsStore; resume: ResumeStore; wanted: WantedStore; usage: UsageStore };
type Props = Stores & { shell: Ready; going: Going };
type Mark = "done" | "skipped" | "failed" | "todo" | "here" | "open";
type Row = { step: OpenStep; mark: Mark; line?: string | undefined; /** The words of the button that opens the step again. */ words?: string };

const marks: Readonly<Record<Mark, string>> = {
  done: "bg-goodSoft text-goodInk",
  skipped: "bg-fill text-ink3",
  failed: "bg-badSoft text-bad",
  todo: "text-mute inset-ring-[1.5px] inset-ring-ringStrong",
  here: "text-accText inset-ring-[1.5px] inset-ring-acc",
  open: "bg-acc text-white",
};
const names: Readonly<Record<Mark, string>> = { done: "font-semibold", skipped: "font-semibold text-ink2", failed: "font-semibold", todo: "text-ink3", here: "font-semibold", open: "" };

/** Tells if the user has been at the step of this mark. */
function hasEnded(mark: Mark): boolean {
  return mark === "done" || mark === "skipped" || mark === "failed";
}

/** Gives a step that opens the focus. */
function show(title: HTMLElement | null): void {
  title?.focus();
}

function Circle({ shell: { settings }, step, mark }: { shell: Ready; step: OpenStep; mark: Mark }) {
  return (
    <span className={`grid size-6 shrink-0 place-items-center rounded-full text-[12px] font-bold ${marks[mark]}`}>
      {mark === "done" && <Icon name="check" size={14} />}
      {mark === "skipped" && <Icon name="minus" size={14} />}
      {mark === "failed" && <Icon name="alert" size={14} />}
      {!hasEnded(mark) && count(settings.language, steps.indexOf(step) + 1)}
    </span>
  );
}

type StepProps = Props & {
  step: OpenStep;
  go?: () => void;
  words?: string | undefined;
  disabled?: boolean;
  /** What pressing the button does, or what it still needs. */
  before?: string | undefined;
  /** A second way on, beside the button. */
  other?: ReactNode;
  /** Why the step's last save failed. */
  failure?: ReactNode;
  /** Goes back to the user's own step. The step has no "Cancel" while it holds something of its own to save or drop. */
  cancel?: (() => void) | undefined;
  children: ReactNode;
};

/** The step the card has open: its body, which alone scrolls, and the way on, which stays in sight. */
function OpenedStep({ shell, onboarding, going, step, go, words, disabled = false, before, other, failure, cancel, children }: StepProps) {
  const { t, settings } = shell;
  const id = useId();
  const number = (value: number): string => count(settings.language, value);
  return (
    <section aria-labelledby={id} className="flex min-h-0 flex-col">
      <div className="flex items-center gap-3 ps-[18px] pe-4 pt-4 pb-2">
        <Circle shell={shell} step={step} mark="open" />
        <h2 ref={show} id={id} tabIndex={-1} className="text-[17px] font-extrabold outline-none">
          {t(`onboarding.step.${step}`)}
        </h2>
        <span className="ms-auto shrink-0 text-[12.5px] text-mute">
          {t("onboarding.number", { number: number(steps.indexOf(step) + 1), all: number(steps.length) })}
        </span>
      </div>
      <div className="flex min-h-0 flex-col gap-3.5 overflow-y-auto ps-[54px] pe-[22px] pt-1 pb-3.5 *:shrink-0">{children}</div>
      <div className="flex flex-col gap-3.5 border-t border-line ps-[54px] pe-[22px] py-3.5">
        {failure}
        {going.error !== undefined && <Failure t={t} title={t("onboarding.failed")} error={going.error} />}
        <div className="flex items-center gap-3.5">
          <button
            type="button"
            disabled={disabled || going.saving}
            onClick={go ?? (() => onboarding.complete(step))}
            className="min-h-10 shrink-0 rounded-[10px] bg-acc px-5 text-[14px] font-bold text-white disabled:opacity-50"
          >
            {words ?? t("onboarding.continue")}
          </button>
          {other}
          {cancel && going.view !== going.step && (
            <button type="button" disabled={going.saving} onClick={cancel} className={quiet}>
              {t("resume.cancel")}
            </button>
          )}
          {before !== undefined && <p className="min-w-0 flex-1 text-[12.5px] leading-[1.45] text-mute">{before}</p>}
        </div>
      </div>
    </section>
  );
}

/** A step the card has closed: what the user did there, or what it will ask. */
function ClosedStep({ shell, onboarding, resume, going, row: { step, mark, line, words: own } }: Props & { row: Row }) {
  const { t } = shell;
  const { work } = useSyncExternalStore(resume.subscribe, resume.read);
  const name = t(`onboarding.step.${step}`);
  const words = own ?? t(mark === "done" ? "models.change" : "models.set_up");
  return (
    <div className="flex min-h-[46px] items-center gap-3 ps-[18px] pe-3.5">
      <Circle shell={shell} step={step} mark={mark} />
      <span className={`shrink-0 text-[14px] ${names[mark]}`}>{name}</span>
      <span className="min-w-0 flex-1 truncate text-[13px] text-mute">{line}</span>
      {hasEnded(mark) && (
        <button
          type="button"
          aria-label={`${words}, ${name}`}
          disabled={going.saving || work?.phase === "reading"}
          onClick={() => onboarding.look(step)}
          className="shrink-0 rounded-lg bg-fill px-[11px] py-1.5 text-[12.5px] font-semibold text-ink2 disabled:opacity-50"
        >
          {words}
        </button>
      )}
    </div>
  );
}

function LanguageStep(props: Props) {
  const { shell, onboarding, going } = props;
  const { t, picked, countries, save } = shell;
  const { language } = picked;
  const country = picked.country ?? computersCountry(countries);
  const [before] = useState({ language, country });
  const label = "flex min-w-0 flex-col gap-1.5";
  const name = "text-[13px] font-semibold text-ink2";

  async function go(): Promise<void> {
    if (await save({ country })) onboarding.complete("language");
  }

  /** Each pick is saved at once, so going back brings the first ones back. */
  async function cancel(): Promise<void> {
    const isSame = language === before.language && country === before.country;
    if (isSame || (await save(before))) onboarding.look(going.step);
  }

  return (
    <OpenedStep
      {...props}
      step="language"
      disabled={country === undefined}
      words={going.step === "language" ? undefined : t("resume.save")}
      before={country === undefined ? t("onboarding.needs_country") : undefined}
      go={() => void go()}
      cancel={() => void cancel()}
    >
      <NotSaved shell={shell} />
      <div className="grid grid-cols-2 gap-4">
        <div className={label}>
          <p id="language" className={name}>
            {t("general.language")}
          </p>
          <LanguageSelect tall labelledBy="language" value={language} pick={(next) => void save({ language: next, country })} />
        </div>
        <div className={label}>
          <p id="country" className={name}>
            {t("general.country")}
          </p>
          <CountrySelect tall shell={shell} labelledBy="country" describedBy="country-line" value={country ?? ""} pick={(next) => void save({ country: next })} />
          <p id="country-line" className="text-[12px] leading-[1.45] text-mute">
            {t("onboarding.country_line")}
          </p>
        </div>
      </div>
    </OpenedStep>
  );
}

function ModelStep(props: Props) {
  const { shell, onboarding, models, resume, usage, going } = props;
  const { t } = shell;
  const state = useSyncExternalStore(models.subscribe, models.read);
  const { kept } = useSyncExternalStore(resume.subscribe, resume.read);
  const pick = state.phase === "kept" ? pickOf(state) : undefined;
  const isChecking = ["queued", "running", "waiting"].includes(pick?.connection?.last_test?.state ?? "");
  const hasNone = state.phase === "kept" && state.providers.every(({ connection }) => connection === null);
  const isReady = state.phase === "kept" && state.providers.some(works);
  const reads = hasNone && kept.phase === "kept" && kept.resume !== null ? t("onboarding.connecting_reads") : undefined;
  const without = t("onboarding.without");
  return (
    <OpenedStep
      {...props}
      step="model"
      disabled={state.phase === "loading" || isChecking}
      words={pick ? t("onboarding.continue_with", { name: t(`models.name.${pick.provider}`) }) : without}
      go={() => onboarding.complete("model", pick?.provider)}
      before={pick ? reads : t("onboarding.no_model")}
      other={
        pick &&
        !isReady && (
          <button type="button" disabled={going.saving} onClick={() => onboarding.complete("model")} className="min-h-10 shrink-0 rounded-[10px] px-3.5 text-[14px] font-semibold text-ink2">
            {without}
          </button>
        )
      }
      cancel={() => onboarding.look(going.step)}
    >
      <p className="text-[14px] leading-[1.55] text-ink2">{t("onboarding.model_line")}</p>
      <Providers shell={shell} store={models} usage={usage} inOnboarding starts={reads} />
    </OpenedStep>
  );
}

function ResumeStep(props: Props) {
  const { shell, onboarding, resume, models, going } = props;
  const isFirstTime = going.step === "resume";
  const state = useSyncExternalStore(resume.subscribe, resume.read);
  const { t } = shell;
  const { work } = state;
  const { isOpen, before } = wayOn(t, isFirstTime, state, useSyncExternalStore(models.subscribe, models.read));
  return (
    <OpenedStep
      {...props}
      step="resume"
      disabled={!isOpen}
      words={isFirstTime ? undefined : t("resume.save")}
      before={before}
      cancel={work === undefined ? () => onboarding.look(going.step) : undefined}
      failure={
        work !== undefined &&
        work.phase !== "reading" &&
        work.error !== undefined && <Failure t={t} title={t("unsaved.title", { value: work.phase === "read" ? work.file.name : t("nav.resume") })} error={work.error} />
      }
    >
      <ResumeBody shell={shell} store={resume} />
    </OpenedStep>
  );
}

function WantedStep(props: Props) {
  const { shell, onboarding, models, wanted } = props;
  const { t } = shell;
  const state = useSyncExternalStore(wanted.subscribe, wanted.read);
  const reader = readerOf(useSyncExternalStore(models.subscribe, models.read));
  const hasTitle = state.phase === "kept" && state.prefs.titles.length > 0;
  return (
    <OpenedStep
      {...props}
      step="wanted"
      words={t("onboarding.find_jobs")}
      disabled={!hasTitle}
      before={state.phase === "kept" && !hasTitle ? t("error.no_title") : undefined}
      failure={state.phase === "kept" && state.unsaved && <Failure t={t} title={t("wanted.unsaved")} error={state.unsaved.error} again={t("unsaved.retry")} retry={state.unsaved.retry} />}
    >
      <Wanted shell={shell} store={wanted} inOnboarding noReader={reader === null ? t("onboarding.no_reader", { row: t("onboarding.step.model") }) : undefined} models={models} fix={() => onboarding.look("model")} />
    </OpenedStep>
  );
}

function body(props: Props): ReactNode {
  switch (props.going.view) {
    case "language":
      return <LanguageStep {...props} />;
    case "model":
      return <ModelStep {...props} />;
    case "resume":
      return <ResumeStep {...props} />;
    case "wanted":
      return <WantedStep {...props} />;
  }
}

function languageLine({ language, country }: Settings): string {
  const { name } = languages[language];
  return country === null ? name : `${name} · ${countryName(language, country)}`;
}

function modelRow(t: Translate, language: Language, models: ModelsState): Row {
  const step = "model";
  if (models.phase === "loading") return { step, mark: "done" };
  if (models.phase === "unopened") return { step, mark: "done", line: t("models.unopened") };
  const connected = models.providers.filter(({ connection }) => connection !== null);
  const working = connected.filter(works).map(({ provider }) => t(`models.name.${provider}`));
  if (working.length > 0) return { step, mark: "done", line: new Intl.ListFormat(language, { type: "conjunction" }).format(working) };
  const [broken] = connected;
  return broken ? { step, mark: "failed", line: whyNot(t, broken), words: fixWords(t, broken) } : { step, mark: "skipped", line: t("onboarding.skipped_model") };
}

function resumeLine(t: Translate, { kept }: ResumeState): string | undefined {
  if (kept.phase === "unopened") return t("resume.unopened");
  if (kept.phase === "loading" || kept.resume === null) return undefined;
  return kept.resume.source_filename ?? t("resume.version", { version: kept.resume.version });
}

/** How far the user is with each step, and the line of its row. */
function rowsOf({ shell: { t, settings }, going: { step: at } }: Props, models: ModelsState, resume: ResumeState): Row[] {
  const todo: Readonly<Record<OpenStep, string | undefined>> = {
    language: undefined,
    model: undefined,
    resume: fileKinds(settings.language),
    wanted: t("onboarding.wanted_line"),
  };
  return steps.map((step): Row => {
    if (step === at) return { step, mark: "here", line: t("onboarding.here") };
    if (!isPast(step, at)) return { step, mark: "todo", line: todo[step] };
    if (step === "model") return modelRow(t, settings.language, models);
    return { step, mark: "done", line: step === "language" ? languageLine(settings) : resumeLine(t, resume) };
  });
}

/** What a new user sees before the app: 1 card with a row for each step, and the open step inside it. */
export function Onboarding(props: Props) {
  const { shell, going, models, resume } = props;
  const { t, settings } = shell;
  const rows = rowsOf(props, useSyncExternalStore(models.subscribe, models.read), useSyncExternalStore(resume.subscribe, resume.read));
  const marked = (mark: Mark): number => rows.filter((row) => row.mark === mark).length;
  const number = (value: number): string => count(settings.language, value);
  const skipped = marked("skipped");
  const ready = { done: number(marked("done")), all: number(steps.length) };
  return (
    <div ref={sendReady} className="flex h-screen flex-col">
      <header className="flex h-14 shrink-0 items-center gap-2 px-6">
        <Casey width={44} />
        <Wordmark />
        <span className="ms-auto flex items-center gap-1.5 text-[12.5px] text-ink3">
          <Icon name="check" size={14} />
          {t("onboarding.saved")}
        </span>
      </header>
      <main className="flex min-h-0 flex-1 flex-col">
        <div className="mx-auto flex min-h-0 w-full max-w-[760px] flex-col gap-4 px-6 pt-[18px] pb-7">
          <h1 id="setup" className="text-[28px] leading-[1.2] font-extrabold tracking-[-0.02em]">
            {`${t("onboarding.title")} `}
            <span className="text-ink3">{skipped === 0 ? t("onboarding.ready", ready) : t("onboarding.ready_skipped", { ...ready, skipped: number(skipped) })}</span>
          </h1>
          <ol aria-labelledby="setup" className="flex min-h-0 flex-col rounded-2xl bg-panel shadow-cardSh">
            {rows.map((row) => (
              <li key={row.step} aria-current={row.step === going.view ? "step" : undefined} className="border-t border-line first:border-t-0 aria-[current=step]:flex aria-[current=step]:min-h-0 aria-[current=step]:flex-col">
                {row.step === going.view ? body(props) : <ClosedStep {...props} row={row} />}
              </li>
            ))}
          </ol>
        </div>
      </main>
    </div>
  );
}
