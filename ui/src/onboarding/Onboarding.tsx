import { type ReactNode, useSyncExternalStore } from "react";
import { Casey } from "../Casey";
import { computersCountry } from "../countries";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { sendReady } from "../ready";
import { ImportFile, ResumeWork } from "../resume/MyResume";
import type { ResumeStore } from "../resume/resume";
import { Providers } from "../settings/AiModels";
import { Card } from "../settings/Card";
import { CountrySelect, LanguageSelect } from "../settings/General";
import type { ModelsStore } from "../settings/models";
import { NotSaved } from "../settings/NotSaved";
import type { Ready } from "../shell";
import type { WantedStore } from "../wanted/store";
import { Wanted } from "../wanted/Wanted";
import { Wordmark } from "../Wordmark";
import { type Going, type OnboardingStore, type OpenStep, steps, titlesModel } from "./store";

const strong = "min-h-10 shrink-0 rounded-[10px] bg-acc px-5 text-[14px] font-bold text-white disabled:opacity-50";
const quiet = "min-h-10 shrink-0 rounded-[10px] bg-panel px-4 text-[13.5px] font-semibold shadow-flat disabled:opacity-50";
const line = "text-[13px] leading-[1.5] text-ink2";

type Stores = { onboarding: OnboardingStore; models: ModelsStore; resume: ResumeStore; wanted: WantedStore };
type Props = Stores & { shell: Ready; going: Going };
type FrameProps = { shell: Ready; title: string; number?: string; beside?: ReactNode; foot: ReactNode; children: ReactNode };

function focus(title: HTMLElement | null): void {
  title?.focus();
}

/** A screen with its own header, its body, and the way on at the bottom, which stays in sight. */
function Frame({ shell: { t }, title, number, beside, foot, children }: FrameProps) {
  return (
    <>
      <header className="flex h-14 shrink-0 items-center gap-2 px-6">
        <Casey width={44} />
        <Wordmark />
        <span className="ms-auto flex items-center gap-1.5 text-[12.5px] text-ink3">
          <Icon name="check" size={14} />
          {t("onboarding.saved")}
        </span>
      </header>
      <main className="min-h-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex min-h-full max-w-[760px] flex-col gap-4 px-6 pt-[18px] pb-7">
          <div className="flex items-start justify-between gap-4">
            <div className="min-w-0">
              {number !== undefined && <p className="text-[12.5px] text-ink3">{number}</p>}
              <h1 ref={focus} tabIndex={-1} className="text-[28px] leading-[1.2] font-extrabold tracking-[-0.02em] outline-none">
                {title}
              </h1>
            </div>
            {beside}
          </div>
          {children}
        </div>
      </main>
      <footer className="shrink-0 border-t border-line bg-panel">
        <div className="mx-auto flex min-h-[68px] max-w-[760px] flex-wrap items-center justify-end gap-x-4 gap-y-2 px-6 py-3">{foot}</div>
      </footer>
    </>
  );
}

type StepProps = Props & {
  step: OpenStep;
  go?: () => void;
  words?: string;
  disabled?: boolean;
  /** What pressing Continue does, or what it still needs. */
  before?: string | undefined;
  beside?: ReactNode;
  children: ReactNode;
};

function StepScreen({ shell, onboarding, going, step, go, words, disabled = false, before, beside, children }: StepProps) {
  const { t, settings } = shell;
  const number = (value: number): string => count(settings.language, value);
  return (
    <Frame
      shell={shell}
      title={t(`onboarding.step.${step}`)}
      number={t("onboarding.number", { number: number(steps.indexOf(step) + 1), all: number(steps.length) })}
      beside={beside}
      foot={
        <>
          {before !== undefined && <p className={`min-w-0 flex-1 ${line}`}>{before}</p>}
          {going.step !== "language" && (
            <button type="button" disabled={going.saving} onClick={() => onboarding.look("map")} className={quiet}>
              {t("onboarding.back")}
            </button>
          )}
          <button type="button" disabled={disabled || going.saving} onClick={go ?? (() => onboarding.complete(step))} className={strong}>
            {words ?? t("onboarding.continue")}
          </button>
        </>
      }
    >
      {going.error !== undefined && <Failure t={t} title={t("onboarding.failed")} error={going.error} />}
      {children}
    </Frame>
  );
}

function LanguageStep(props: Props) {
  const { shell, onboarding } = props;
  const { t, picked, countries, save } = shell;
  const country = picked.country ?? computersCountry(countries);
  const label = "flex min-w-0 flex-[1_1_260px] flex-col gap-1.5";
  const name = "text-[13px] font-semibold text-ink2";

  async function go(): Promise<void> {
    if (await save({ country })) onboarding.complete("language");
  }

  return (
    <StepScreen {...props} step="language" disabled={country === undefined} go={() => void go()}>
      <NotSaved shell={shell} />
      <Card>
        <div className="flex flex-wrap gap-4 p-5">
          <div className={label}>
            <p id="language" className={name}>
              {t("general.language")}
            </p>
            <LanguageSelect labelledBy="language" value={picked.language} pick={(language) => void save({ language, country })} />
          </div>
          <div className={label}>
            <p id="country" className={name}>
              {t("general.country")}
            </p>
            <CountrySelect shell={shell} labelledBy="country" describedBy="country-line" value={country ?? ""} pick={(next) => void save({ country: next })} />
            <p id="country-line" className="text-[12px] leading-[1.45] text-mute">
              {t("onboarding.country_line")}
            </p>
          </div>
        </div>
      </Card>
    </StepScreen>
  );
}

function ModelStep(props: Props) {
  const { shell, models } = props;
  const { t } = shell;
  const state = useSyncExternalStore(models.subscribe, models.read);
  const isWithout = state.phase === "kept" && state.providers.every(({ connection }) => connection === null);
  return (
    <StepScreen
      {...props}
      step="model"
      disabled={state.phase === "loading"}
      words={isWithout ? t("onboarding.without") : undefined}
      before={isWithout ? t("onboarding.no_model") : undefined}
    >
      <p className={line}>{t("onboarding.model_line")}</p>
      <Providers shell={shell} store={models} />
    </StepScreen>
  );
}

function ResumeStep(props: Props) {
  const { shell, models, resume, wanted } = props;
  const { t } = shell;
  const { kept, work } = useSyncExternalStore(resume.subscribe, resume.read);
  useSyncExternalStore(models.subscribe, models.read);
  useSyncExternalStore(wanted.subscribe, wanted.read);
  const isReady = kept.phase === "kept" && kept.resume !== null && (work === undefined || work.phase === "unread");
  const model = titlesModel(models, wanted);
  return (
    <StepScreen
      {...props}
      step="resume"
      disabled={!isReady}
      before={isReady && model !== undefined ? t("onboarding.resume_call", { model }) : undefined}
      beside={<ImportFile shell={shell} store={resume} />}
    >
      <ResumeWork shell={shell} store={resume} />
    </StepScreen>
  );
}

function WantedStep(props: Props) {
  const { shell, wanted } = props;
  const state = useSyncExternalStore(wanted.subscribe, wanted.read);
  const hasTitle = state.phase === "kept" && state.prefs.titles.length > 0;
  return (
    <StepScreen
      {...props}
      step="wanted"
      disabled={!hasTitle}
      before={state.phase === "kept" && !hasTitle ? shell.t("error.no_title") : undefined}
    >
      <Wanted shell={shell} store={wanted} needsTitle={false} />
    </StepScreen>
  );
}

function Stop({ shell: { t, settings }, onboarding, step, at }: { shell: Ready; onboarding: OnboardingStore; step: OpenStep; at: number }) {
  const spot = steps.indexOf(step);
  const name = t(`onboarding.step.${step}`);
  const look = spot < at ? "bg-goodSoft text-goodInk" : spot === at ? "bg-acc text-white" : "bg-fill text-ink3";
  return (
    <li aria-current={spot === at ? "step" : undefined} className="flex min-h-[54px] items-center gap-3 border-t border-line px-[18px] first:border-t-0">
      <span className={`grid size-6 shrink-0 place-items-center rounded-full text-[12px] font-bold ${look}`}>
        {spot < at ? <Icon name="check" size={14} /> : count(settings.language, spot + 1)}
      </span>
      <span className={`min-w-0 flex-1 text-[14px] ${spot === at ? "font-bold" : "font-semibold text-ink2"}`}>{name}</span>
      {spot < at && (
        <button
          type="button"
          aria-label={`${t("models.change")}, ${name}`}
          onClick={() => onboarding.look(step)}
          className="min-h-[34px] shrink-0 rounded-[9px] bg-fill px-3 text-[12.5px] font-semibold text-ink2"
        >
          {t("models.change")}
        </button>
      )}
      {spot === at && <span className="shrink-0 rounded-full bg-accSoft px-[9px] py-[3px] text-[11.5px] font-bold text-accText">{t("onboarding.now")}</span>}
    </li>
  );
}

function PathMap({ shell, onboarding, next }: { shell: Ready; onboarding: OnboardingStore; next: OpenStep }) {
  const { t, settings } = shell;
  const at = steps.indexOf(next);
  const number = (value: number): string => count(settings.language, value);
  return (
    <Frame
      shell={shell}
      title={t("onboarding.title")}
      foot={
        <>
          <p className="min-w-0 flex-1 text-[14px] font-semibold">{t("onboarding.next", { step: t(`onboarding.step.${next}`) })}</p>
          <button type="button" onClick={() => onboarding.look(next)} className={strong}>
            {t("onboarding.continue")}
          </button>
        </>
      }
    >
      <p className={line}>{t("onboarding.quit")}</p>
      <div className="flex items-center gap-3">
        <p className="shrink-0 text-[13px] font-bold">{t("onboarding.done", { done: number(at), all: number(steps.length) })}</p>
        <div aria-hidden="true" className="flex h-1.5 flex-1 gap-1">
          {steps.map((step, spot) => (
            <span key={step} className={`flex-1 rounded-full ${spot < at ? "bg-good" : "bg-segTodo"}`} />
          ))}
        </div>
      </div>
      <Card>
        <ol>
          {steps.map((step) => (
            <Stop key={step} shell={shell} onboarding={onboarding} step={step} at={at} />
          ))}
        </ol>
      </Card>
    </Frame>
  );
}

function YouAreSet({ shell, onboarding }: { shell: Ready; onboarding: OnboardingStore }) {
  const { t } = shell;
  return (
    <Frame
      shell={shell}
      title={t("onboarding.set")}
      foot={
        <button type="button" onClick={onboarding.finish} className={strong}>
          {t("onboarding.open")}
        </button>
      }
    >
      <div className="flex flex-1 flex-col items-center justify-center gap-4 text-center">
        <Casey width={120} />
        <p className="max-w-[460px] text-[15px] leading-[1.55]">{t("onboarding.set_line")}</p>
      </div>
    </Frame>
  );
}

function view(props: Props): ReactNode {
  const { shell, onboarding, going } = props;
  switch (going.view) {
    case "language":
      return <LanguageStep {...props} />;
    case "model":
      return <ModelStep {...props} />;
    case "resume":
      return <ResumeStep {...props} />;
    case "wanted":
      return <WantedStep {...props} />;
    case "map":
      return going.step !== "done" && <PathMap shell={shell} onboarding={onboarding} next={going.step} />;
    case "set":
      return <YouAreSet shell={shell} onboarding={onboarding} />;
  }
}

/** What a new user sees before the app: 4 steps, and the map of them between 2 steps. */
export function Onboarding(props: Props) {
  return (
    <div ref={sendReady} key={props.going.view} className="flex h-screen flex-col">
      {view(props)}
    </div>
  );
}
