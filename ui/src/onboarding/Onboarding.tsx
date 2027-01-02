import { type ReactNode, useId, useState, useSyncExternalStore } from "react";
import type { InstalledChrome, Language, Settings } from "../api/types";
import type { ApplicantStore } from "../applicant/store";
import { Casey } from "../Casey";
import { computersCountry, countryName } from "../countries";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { languages, type Translate } from "../i18n/i18n";
import { Icon, type IconName } from "../icons";
import { sendReady } from "../ready";
import type { ReferralsState, ReferralsStore } from "../referrals/store";
import { fileKinds } from "../resume/MyResume";
import type { ResumeState, ResumeStore } from "../resume/resume";
import { fixWords, Providers, whyNot } from "../settings/Providers";
import { stepQuiet } from "../settings/controls";
import { CountrySelect, LanguageSelect } from "../settings/General";
import { readsResume } from "../settings/cost";
import type { MailboxState, MailboxStore } from "../settings/mail";
import { whyUnread } from "../settings/Mailbox";
import { type ModelsState, type ModelsStore, pickOf, readerOf, works } from "../settings/models";
import { NotSaved } from "../settings/NotSaved";
import type { Ready } from "../shell";
import type { UsageStore } from "../usage/store";
import type { WantedState, WantedStore } from "../wanted/store";
import { jobTypes, Wanted } from "../wanted/Wanted";
import { Wordmark } from "../Wordmark";
import { AutopilotBody } from "./AutopilotBody";
import { ChromeBody } from "./ChromeBody";
import type { ChromeStore } from "./chrome";
import { MailboxBody, providerOf } from "./MailboxBody";
import { PeopleBody } from "./PeopleBody";
import { ResumeBody, wayOn } from "./ResumeBody";
import { type Going, isPast, numberOf, type OnboardingStore, type OpenStep, stepsOf } from "./store";

type Stores = { onboarding: OnboardingStore; chrome: ChromeStore; models: ModelsStore; resume: ResumeStore; wanted: WantedStore; mailbox: MailboxStore; applicant: ApplicantStore; usage: UsageStore; referrals: ReferralsStore };
type Props = Stores & { shell: Ready; going: Going };
type Mark = "done" | "skipped" | "failed" | "todo" | "here" | "open" | "blocked";
type Way = "on" | "around" | "skip";
type Row = { step: OpenStep; mark: Mark; line?: string | undefined; /** The words of the button that opens the step again. */ words?: string };

const marks: Readonly<Record<Mark, string>> = {
  done: "bg-goodSoft text-goodInk",
  skipped: "bg-fill text-ink3",
  failed: "bg-badSoft text-bad",
  todo: "text-mute inset-ring-[1.5px] inset-ring-ringStrong",
  here: "text-accText inset-ring-[1.5px] inset-ring-acc",
  open: "bg-acc text-white",
  blocked: "bg-warnSoft text-warnInk",
};
const optional: readonly OpenStep[] = ["mailbox", "people"];
/** The steps whose body is too tall for what the other rows leave of the window. */
const tall: readonly OpenStep[] = ["wanted", ...optional, "autopilot"];
const names: Readonly<Record<Mark, string>> = { done: "font-semibold", skipped: "font-semibold text-ink2", failed: "font-semibold", todo: "font-medium text-ink3", here: "font-semibold", open: "", blocked: "" };

const ways: Readonly<Record<Way, string>> = {
  on: "min-h-10 bg-acc px-5 text-14 font-bold text-white",
  around: "min-h-10 bg-panel px-[18px] text-14 font-semibold ring-1 ring-line",
  skip: "min-h-[38px] bg-fill px-3.5 text-13.5 font-semibold text-ink2",
};

/** Scrolls the page and not the open step, and starts at the end, so a message that shows above a button leaves the button in sight. */
const toItsEnd = "scroll-pane flex-col-reverse";
/** The middle of the window, where a scroll bar beside the page does not move the card. */
const inTheMiddle = "ms-[calc(50vw-404px)] mb-auto shrink-0 pb-2";

/** Tells if the user has been at the step of this mark. */
function hasEnded(mark: Mark): boolean {
  return mark === "done" || mark === "skipped" || mark === "failed";
}

/** Gives a step that opens the focus. */
function show(title: HTMLElement | null): void {
  title?.focus();
}

function Circle({ shell: { settings }, going, step, mark }: { shell: Ready; going: Going; step: OpenStep; mark: Mark }) {
  return (
    <span className={`grid size-6 shrink-0 place-items-center rounded-full text-12 font-bold ${marks[mark]}`}>
      {mark === "done" && <Icon name="check" size={14} />}
      {mark === "skipped" && <Icon name="minus" size={14} />}
      {mark === "failed" && <Icon name="alert" size={14} />}
      {mark === "blocked" && <Icon name="alert" size={13} />}
      {!hasEnded(mark) && mark !== "blocked" && count(settings.language, numberOf(step, going))}
    </span>
  );
}

function Optional({ shell: { t } }: { shell: Ready }) {
  return <span className="shrink-0 rounded-full bg-fill px-[7px] py-0.5 text-11 font-bold text-ink3">{t("onboarding.optional")}</span>;
}

type StepProps = Props & {
  step: OpenStep;
  go?: () => void;
  words?: string | undefined;
  icon?: IconName | undefined;
  disabled?: boolean;
  /** What pressing the button does, or what it still needs. */
  before?: string | undefined;
  /** A second way on, beside the button. */
  other?: ReactNode;
  /** Why the step's last save failed. */
  failure?: ReactNode;
  /** Where the button leads: `on` with what the step needs, `around` a step that lacks it, or past one the user may `skip`. */
  way?: Way;
  /** Goes back to the user's own step. The step has no "Cancel" while it holds something of its own to save or drop. */
  cancel?: (() => void) | undefined;
  children: ReactNode;
};

/** The step the card has open: its body, which scrolls where the card fills the window, and the way on, which stays in sight. */
function OpenedStep({ shell, onboarding, going, step, go, words, icon, disabled = false, before, other, failure, way = "on", cancel, children }: StepProps) {
  const { t, settings } = shell;
  const id = useId();
  const number = (value: number): string => count(settings.language, value);
  return (
    <section aria-labelledby={id} className="flex min-h-0 flex-col">
      <div className="flex items-center gap-3 ps-[18px] pe-4 pt-4 pb-2">
        <Circle shell={shell} going={going} step={step} mark={way === "around" ? "blocked" : "open"} />
        <h2 ref={show} id={id} tabIndex={-1} className="text-17 font-extrabold outline-none">
          {t(`onboarding.step.${step}`, { site: going.site })}
        </h2>
        {optional.includes(step) && <Optional shell={shell} />}
        <span className="ms-auto shrink-0 text-12.5 text-mute">
          {t("onboarding.number", { number: number(numberOf(step, going)), all: number(stepsOf(going).length) })}
        </span>
      </div>
      <div className={`flex min-h-0 flex-col gap-3.5 ps-[54px] py-1 *:shrink-0 ${tall.includes(step) ? "pe-[22px]" : "more-below scroll-pane pe-3"}`}>{children}</div>
      <div className="flex flex-col gap-3.5 ps-[54px] pe-[22px] pt-2.5 pb-[22px]">
        {failure}
        {going.error !== undefined && <Failure t={t} title={t("onboarding.failed")} error={going.error} />}
        <div className="flex flex-wrap items-center gap-x-3.5 gap-y-2.5">
          <button
            type="button"
            disabled={disabled || going.saving}
            onClick={go ?? (() => onboarding.complete(step))}
            className={`flex shrink-0 items-center gap-2 rounded-[10px] disabled:opacity-50 ${ways[way]}`}
          >
            {icon && <Icon name={icon} size={16} />}
            {words ?? t("onboarding.continue")}
          </button>
          {other}
          {cancel && going.view !== going.step && (
            <button type="button" disabled={going.saving} onClick={cancel} className={stepQuiet}>
              {t("resume.cancel")}
            </button>
          )}
          {before && <p className="min-w-0 flex-[1_1_220px] text-12.5 leading-1.45 text-mute">{before}</p>}
        </div>
      </div>
    </section>
  );
}

/** A step the card has closed: what the user did there, or what it will ask. */
function ClosedStep({ shell, onboarding, resume, going, row: { step, mark, line, words: own } }: Props & { row: Row }) {
  const { t } = shell;
  const { work } = useSyncExternalStore(resume.subscribe, resume.read);
  const name = t(`onboarding.step.${step}`, { site: going.site });
  const words = own ?? t(mark === "done" ? "models.change" : "models.set_up");
  return (
    <div className="flex min-h-[46px] items-center gap-3 ps-[18px] pe-3.5">
      <Circle shell={shell} going={going} step={step} mark={mark} />
      <span className={`shrink-0 text-14 ${names[mark]}`}>{name}</span>
      {optional.includes(step) && <Optional shell={shell} />}
      <span className="min-w-0 flex-1 truncate text-13 text-mute">{line}</span>
      {hasEnded(mark) && (
        <button
          type="button"
          aria-label={`${words}, ${name}`}
          disabled={going.saving || work?.phase === "reading"}
          onClick={() => onboarding.look(step)}
          className="shrink-0 rounded-lg bg-fill px-[11px] py-1.5 text-12.5 font-semibold text-ink2 disabled:opacity-50"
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
  const name = "text-13 font-semibold text-ink2";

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
          <p id="country-line" className="text-12 text-mute">
            {t("onboarding.country_line")}
          </p>
        </div>
      </div>
    </OpenedStep>
  );
}

function ModelStep(props: Props) {
  const { shell, onboarding, models, usage, going } = props;
  const { t } = shell;
  const state = useSyncExternalStore(models.subscribe, models.read);
  const pick = state.phase === "kept" ? pickOf(state) : undefined;
  const isChecking = ["queued", "running", "waiting"].includes(pick?.connection?.last_test?.state ?? "");
  const isReady = state.phase === "kept" && state.providers.some(works);
  const without = t("onboarding.without");
  return (
    <OpenedStep
      {...props}
      step="model"
      disabled={state.phase === "loading" || isChecking}
      words={pick ? t("onboarding.continue_with", { name: t(`models.name.${pick.provider}`) }) : without}
      go={() => onboarding.complete("model", pick?.provider)}
      before={state.phase === "kept" && pick ? readsResume(shell, state, pick) : t("onboarding.no_model")}
      other={
        pick &&
        !isReady && (
          <button type="button" disabled={going.saving} onClick={() => onboarding.complete("model")} className="min-h-10 shrink-0 rounded-[10px] px-3.5 text-14 font-semibold text-ink2">
            {without}
          </button>
        )
      }
      cancel={() => onboarding.look(going.step)}
    >
      <p className="text-14 leading-1.55 text-ink2">{t("onboarding.model_line")}</p>
      <Providers shell={shell} store={models} usage={usage} inOnboarding />
    </OpenedStep>
  );
}

function ResumeStep(props: Props) {
  const { shell, onboarding, resume, models, going } = props;
  const isFirstTime = going.step === "resume";
  const state = useSyncExternalStore(resume.subscribe, resume.read);
  const { t } = shell;
  const { work } = state;
  const { isOpen, before } = wayOn(shell, isFirstTime, state, useSyncExternalStore(models.subscribe, models.read));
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
      disabled={!hasTitle}
      before={state.phase === "kept" && !hasTitle ? t("error.no_title") : undefined}
      failure={state.phase === "kept" && state.unsaved && <Failure t={t} title={t("wanted.unsaved")} error={state.unsaved.error} again={t("unsaved.retry")} retry={state.unsaved.retry} />}
    >
      <Wanted shell={shell} store={wanted} inOnboarding noReader={reader === null ? t("onboarding.no_reader", { row: t("onboarding.step.model") }) : undefined} models={models} fix={() => onboarding.look("model")} />
    </OpenedStep>
  );
}

function ChromeStep(props: Props) {
  const { shell, onboarding, chrome, going } = props;
  const { t } = shell;
  const { answer, isAsking, unopened } = useSyncExternalStore(chrome.subscribe, chrome.read);
  const isBlocked = answer !== undefined && answer.phase !== "ready";
  return (
    <OpenedStep
      {...props}
      step="chrome"
      way={isBlocked ? "around" : "on"}
      disabled={answer === undefined}
      words={isBlocked ? t("onboarding.chrome.without") : undefined}
      before={isAsking ? t("models.plan.looking") : undefined}
      go={going.step === "chrome" ? undefined : () => onboarding.look(going.step)}
      failure={unopened && <Failure t={t} title={t("applications.mail.link_unopened")} error={unopened.error} />}
    >
      <ChromeBody shell={shell} store={chrome} answer={answer} />
    </OpenedStep>
  );
}

function MailboxStep(props: Props) {
  const { shell, onboarding, mailbox, applicant } = props;
  const { t } = shell;
  const state = useSyncExternalStore(mailbox.subscribe, mailbox.read);
  const known = useSyncExternalStore(applicant.subscribe, applicant.read);
  const { form, failed, status } = state.phase === "kept" ? state : {};
  const isConnected = status !== undefined && status.mailbox !== null;

  function goOn(): void {
    if (form?.phase === "waiting") mailbox.cancelSignIn();
    onboarding.complete("mailbox");
  }

  return (
    <OpenedStep
      {...props}
      step="mailbox"
      way={isConnected ? "on" : "skip"}
      disabled={form?.phase === "connecting"}
      words={isConnected ? undefined : t("onboarding.skip")}
      before={isConnected ? undefined : t("onboarding.mailbox.skip_line")}
      go={goOn}
      failure={failed && <Failure t={t} title={t("models.failed")} error={failed.error} />}
    >
      <MailboxBody shell={shell} store={mailbox} state={state} resumeAddress={known.phase === "known" ? known.applicant.from_resume.email : undefined} />
    </OpenedStep>
  );
}

function PeopleStep(props: Props) {
  const { shell, onboarding, referrals, going } = props;
  const { t } = shell;
  const { people, failed } = useSyncExternalStore(referrals.subscribe, referrals.read);
  const state = people.phase === "listed" ? people.list.account.state : undefined;
  const isOff = state === "off";
  const isConnected = state !== undefined && !isOff;
  const skip = t("onboarding.skip");
  return (
    <OpenedStep
      {...props}
      step="people"
      way={state === undefined ? "skip" : "on"}
      icon={isOff ? "people" : undefined}
      words={isConnected ? undefined : isOff ? t("referrals.connect", { site: going.site }) : skip}
      go={isOff ? referrals.connect : undefined}
      other={
        isOff && (
          <button type="button" disabled={going.saving} onClick={() => onboarding.complete("people")} className="min-h-10 shrink-0 rounded-[10px] bg-fill px-3.5 text-14 font-semibold text-ink2 disabled:opacity-50">
            {skip}
          </button>
        )
      }
      before={isConnected ? undefined : t("onboarding.people.skip_line")}
      failure={failed && <Failure t={t} title={t(`referrals.failed.${failed.act}`)} error={failed.error} />}
    >
      <PeopleBody shell={shell} store={referrals} people={people} />
    </OpenedStep>
  );
}

function AutopilotStep(props: Props) {
  const { shell, onboarding, going } = props;
  const { t, save } = shell;

  async function go(): Promise<void> {
    if (await save({ autopilot_apply: going.applies })) onboarding.complete("autopilot");
  }

  return (
    <OpenedStep {...props} step="autopilot" words={t("onboarding.finish")} go={() => void go()} failure={<NotSaved shell={shell} />}>
      <AutopilotBody shell={shell} applies={going.applies} pick={onboarding.answer} />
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
    case "chrome":
      return <ChromeStep {...props} />;
    case "mailbox":
      return <MailboxStep {...props} />;
    case "people":
      return <PeopleStep {...props} />;
    case "autopilot":
      return <AutopilotStep {...props} />;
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

function wantedLine(t: Translate, language: Language, wanted: WantedState): string | undefined {
  if (wanted.phase === "unopened") return t("wanted.unopened");
  if (wanted.phase === "loading") return undefined;
  const { titles, places, job_types } = wanted.prefs;
  const counted = (key: "titles" | "places", { length }: readonly unknown[]): string => t(`onboarding.${key}`, { count: length, number: count(language, length) });
  const types = job_types.map((type) => t(`wanted.type.${type}`));
  return [
    counted("titles", titles),
    places.length === 0 ? t("onboarding.any_place") : counted("places", places),
    types.length === jobTypes.length ? t("onboarding.all_types") : new Intl.ListFormat(language, { type: "conjunction" }).format(types),
  ].join(" · ");
}

function mailboxRow(t: Translate, mailbox: MailboxState): Row {
  const step = "mailbox";
  if (mailbox.phase === "loading") return { step, mark: "done" };
  if (mailbox.phase === "unopened") return { step, mark: "failed", line: t("mailbox.unopened") };
  const { mailbox: connected } = mailbox.status;
  if (connected === null) return { step, mark: "skipped", line: t("onboarding.mailbox.skipped") };
  if (connected.error_code !== null) return { step, mark: "failed", line: whyUnread(t, connected), words: t("models.change") };
  return { step, mark: "done", line: `${connected.address} · ${providerOf(connected)}` };
}

function peopleRow(t: Translate, { people }: ReferralsState): Row {
  const step = "people";
  if (people.phase === "loading") return { step, mark: "done" };
  if (people.phase === "unopened") return { step, mark: "failed", line: t("referrals.unopened") };
  const { state, name } = people.list.account;
  if (state === "off") return { step, mark: "skipped", line: t("onboarding.people.skipped") };
  return state === "connected" ? { step, mark: "done", line: t("referrals.settings.connected", { name }) } : { step, mark: "failed", line: t("referrals.standing.paused"), words: t("models.change") };
}

function chromeLine({ t, system }: Ready, { version }: InstalledChrome): string {
  return t(`onboarding.chrome.found.${system}`, { version: version.split(".")[0] });
}

/** How far the user is with each step, and the line of its row. */
function rowsOf({ shell, going }: Props, models: ModelsState, resume: ResumeState, wanted: WantedState, chrome: InstalledChrome | undefined, mailbox: MailboxState, referrals: ReferralsState): Row[] {
  const { t, settings } = shell;
  const { step: at } = going;
  const todo: Readonly<Record<OpenStep, string | undefined>> = {
    language: undefined,
    model: undefined,
    resume: fileKinds(settings.language),
    wanted: t("onboarding.wanted_line"),
    chrome: undefined,
    mailbox: t("onboarding.mailbox.before"),
    people: t("onboarding.people.before"),
    autopilot: t("onboarding.autopilot.before"),
  };
  const done: Readonly<Record<Exclude<OpenStep, "model" | "mailbox" | "people" | "autopilot">, string | undefined>> = {
    language: languageLine(settings),
    resume: resumeLine(t, resume),
    wanted: wantedLine(t, settings.language, wanted),
    chrome: chrome && chromeLine(shell, chrome),
  };
  return stepsOf(going).map((step): Row => {
    if (step === at) return { step, mark: "here", line: t("onboarding.here") };
    if (step === "autopilot" || (!isPast(step, at) && !(step === "chrome" && chrome))) return { step, mark: "todo", line: todo[step] };
    if (step === "model") return modelRow(t, settings.language, models);
    if (step === "people") return peopleRow(t, referrals);
    return step === "mailbox" ? mailboxRow(t, mailbox) : { step, mark: "done", line: done[step] };
  });
}

/** What a new user sees before the app: 1 card with a row for each step, and the open step inside it. */
export function Onboarding(props: Props) {
  const { shell, going, models, resume, wanted, chrome, mailbox, referrals } = props;
  const { t, settings } = shell;
  const { answer } = useSyncExternalStore(chrome.subscribe, chrome.read);
  const rows = rowsOf(
    props,
    useSyncExternalStore(models.subscribe, models.read),
    useSyncExternalStore(resume.subscribe, resume.read),
    useSyncExternalStore(wanted.subscribe, wanted.read),
    answer?.phase === "ready" ? answer.chrome : undefined,
    useSyncExternalStore(mailbox.subscribe, mailbox.read),
    useSyncExternalStore(referrals.subscribe, referrals.read),
  );
  const marked = (mark: Mark): number => rows.filter((row) => row.mark === mark).length;
  const number = (value: number): string => count(settings.language, value);
  const skipped = marked("skipped");
  const ready = { done: number(marked("done")), all: number(rows.length) };
  const isWhole = tall.includes(going.view);
  return (
    <div ref={sendReady} className="flex h-screen flex-col">
      <header className="flex h-14 shrink-0 items-center gap-2 px-6">
        <Casey width={44} />
        <Wordmark />
        <span className="ms-auto flex items-center gap-1.5 text-12.5 text-ink3">
          <Icon name="check" size={14} />
          {t("onboarding.saved")}
        </span>
      </header>
      <main className={`flex min-h-0 flex-1 ${isWhole ? toItsEnd : "flex-col"}`}>
        <div className={`flex w-full max-w-[808px] flex-col gap-4 px-6 pt-[18px] ${isWhole ? inTheMiddle : "mx-auto min-h-0 pb-7"}`}>
          <h1 id="setup" className="text-28 leading-1.2 font-extrabold tracking-title">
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
