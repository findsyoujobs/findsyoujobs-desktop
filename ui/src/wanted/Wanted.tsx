import { useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { Billing, ErrorCode, JobType, Prefs, PrefsPatch, TitlesCall, WantedPlace, WantedWorkplace } from "../api/types";
import { daysWords } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { chosen, pill } from "../pill";
import { paidWords, readCost } from "../settings/cost";
import { isRefused, type ModelsStore, type Payer, readerOf } from "../settings/models";
import { fixWords } from "../settings/Providers";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { because, goesOn, joined } from "../usage/holds";
import { inSettings, inStep, type Look } from "./look";
import { Pay } from "./Pay";
import { Picker } from "./Picker";
import { findPlaces, findTitles, type Kept, placeName, type WantedStore } from "./store";

const workplaces = ["remote", "hybrid", "onsite"] as const satisfies readonly WantedWorkplace[];
export const jobTypes = ["full_time", "part_time", "contract", "temporary", "internship", "volunteer", "per_diem", "other"] as const satisfies readonly JobType[];
const ages = [null, 1, 3, 7, 14, 30] as const satisfies readonly Prefs["freshness_days"][];
const nothingToAsk: readonly (ErrorCode | undefined)[] = ["no_model", "no_resume"];

/** The way to an AI model that its provider refused. */
type Fix = { words: string; go: () => void } | undefined;
type Props = {
  shell: Ready;
  store: WantedStore;
  models: ModelsStore;
  /** Leads to the AI models. */
  fix: () => void;
  inOnboarding?: boolean;
  noReader?: string | undefined;
};
type FormProps = { shell: Ready; look: Look; prefs: Prefs; save: (patch: PrefsPatch) => void };
type AskProps = { shell: Ready; look: Look; noReader: string | undefined; payer: Payer | undefined };

/** `all` with `item` turned on or off, in the order of `all`. */
function turned<T>(all: readonly T[], on: readonly T[], item: T): T[] {
  return all.filter((other) => (other === item) !== on.includes(other));
}

/** Names the call that reads the resume, and what it likely costs. */
function callWords(shell: Ready, payer: Payer | undefined): string {
  return joined(shell.t("wanted.one_call"), readCost(shell, payer));
}

function Ask({ shell, look, words, noReader, payer, suggest }: AskProps & { words: string; suggest: () => void }) {
  if (noReader !== undefined) return <p className={look.line}>{noReader}</p>;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
      <button type="button" onClick={suggest} className={`${look.ask} flex items-center gap-1.5`}>
        <Icon name="spark" size={14} />
        {words}
      </button>
      <p className={`min-w-0 flex-[1_1_200px] ${look.line}`}>{callWords(shell, payer)}</p>
    </div>
  );
}

/** What the call for titles cost, by the app's ledger. */
function Paid({ shell: { t, settings }, look, asked: { model, cost_usd, cost_source, state } }: { shell: Ready; look: Look; asked: TitlesCall }) {
  if (cost_source === null) return null;
  const read = model !== null && state === "succeeded" ? `${t("wanted.read", { model })} ` : "";
  const cost = cost_usd === null ? "" : dollars(settings.language, cost_usd);
  return <p className={look.line}>{`${read}${paidWords(t, cost_source, cost_usd, (way) => t(`wanted.paid.${way}`, { cost }))}`}</p>;
}

function NoTitles({ shell, look, store, payer, fix, error, line }: { shell: Ready; look: Look; store: WantedStore; payer: Payer | undefined; fix: Fix; error: unknown; line?: string | undefined }) {
  const { t } = shell;
  if (error instanceof CoreError && nothingToAsk.includes(error.code)) {
    return <p role="status" className={look.line}>{`${t(`error.${error.code}`)} ${t("wanted.by_hand")}`}</p>;
  }
  const next = fix ? { again: fix.words, retry: fix.go } : { again: t("failed.retry"), retry: store.suggest, cost: callWords(shell, payer) };
  return <Failure t={t} title={t("wanted.failed")} holds={t("wanted.by_hand")} error={error} line={line} {...next} />;
}

/** The titles the user's AI model finds in their resume: how the call goes, what it cost, and what to add. */
function Suggested({ shell, look, store, noReader, payer, fix, state: { prefs, unasked } }: AskProps & { store: WantedStore; fix: Fix; state: Kept }) {
  const { t } = shell;
  const { titles_call: asked, suggested } = prefs;
  if (unasked) return <NoTitles shell={shell} look={look} store={store} payer={payer} fix={fix} error={unasked.error} />;
  if (asked?.waits_for) {
    return <p role="status" className={`font-semibold text-warnInk ${look.note}`}>{joined(because(shell, asked.waits_for), goesOn(shell, asked.waits_for))}</p>;
  }
  if (asked?.state === "queued" || asked?.state === "running") {
    return (
      <p role="status" className={`flex items-center gap-1.5 font-semibold text-accText ${look.note}`}>
        <Icon name="spark" size={14} />
        {t("wanted.reading")}
      </p>
    );
  }
  if (asked && asked.state !== "succeeded") {
    const { error_code } = asked;
    const error = error_code === null ? undefined : new CoreError("titles.from_resume", error_code, "");
    return (
      <>
        <NoTitles shell={shell} look={look} store={store} payer={payer} fix={fix} error={error} line={error_code === null ? t("wanted.interrupted") : undefined} />
        <Paid shell={shell} look={look} asked={asked} />
      </>
    );
  }
  if (suggested === null) return <Ask shell={shell} look={look} words={t("wanted.suggest")} noReader={noReader} payer={payer} suggest={store.suggest} />;
  const taken = new Set(prefs.titles.map((title) => title.toLowerCase()));
  const rest = suggested.titles.filter((title) => !taken.has(title.toLowerCase()));
  return (
    <>
      {rest.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className={look.line}>{t("wanted.suggested")}</p>
          <ul aria-label={t("wanted.suggested")} className="flex flex-wrap gap-1.5">
            {rest.map((title) => (
              <li key={title} className="max-w-full">
                <button
                  type="button"
                  aria-label={t("wanted.add", { name: title })}
                  onClick={() => store.save({ titles: [...prefs.titles, title] })}
                  className={`${pill} ${look.chip} flex items-center gap-1.5 ${chosen(false)}`}
                >
                  <Icon name="plus" size={13} />
                  <span dir="auto" className="min-w-0 text-start wrap-anywhere">
                    {title}
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
      {asked && <Paid shell={shell} look={look} asked={asked} />}
      {suggested.is_old && (
        <>
          <p className={look.line}>{t("wanted.old")}</p>
          <Ask shell={shell} look={look} words={t("wanted.again")} noReader={noReader} payer={payer} suggest={store.suggest} />
        </>
      )}
    </>
  );
}

function Workplaces({ shell: { t }, look, prefs, save }: FormProps) {
  return (
    <fieldset>
      <legend className={`float-start w-full pb-1.5 ${look.name}`}>{t("discover.where")}</legend>
      <div className="clear-both flex flex-wrap gap-1.5">
        {workplaces.map((workplace) => {
          const on = prefs.workplaces.includes(workplace);
          const locked = on && prefs.workplaces.length === 1;
          return (
            <button
              key={workplace}
              type="button"
              aria-pressed={on}
              disabled={locked}
              title={locked ? t("wanted.keep_one") : undefined}
              onClick={() => save({ workplaces: turned(workplaces, prefs.workplaces, workplace) })}
              className={`${pill} ${look.chip} flex items-center gap-1.5 ${chosen(on, look.chosen)}`}
            >
              <Icon name={on ? "check" : "plus"} size={13} />
              {t(`discover.workplace.${workplace}`)}
            </button>
          );
        })}
      </div>
    </fieldset>
  );
}

function JobTypes({ shell: { t }, look, prefs, save }: FormProps) {
  return (
    <fieldset>
      <legend className="float-start w-full pb-2">
        <span className={look.name}>{t("wanted.types")}</span> <span className={look.line}>{t("wanted.types_line")}</span>
      </legend>
      <div className="clear-both grid grid-cols-[repeat(auto-fill,minmax(140px,1fr))] gap-x-3.5 gap-y-1.5">
        {jobTypes.map((type) => {
          const on = prefs.job_types.includes(type);
          return (
            <label key={type} className={`flex min-h-[30px] items-center gap-2 ${look.chip}`}>
              <Switch
                on={on}
                locked={on && prefs.job_types.length === 1 ? t("wanted.keep_one") : undefined}
                turn={() => save({ job_types: turned(jobTypes, prefs.job_types, type) })}
              />
              {t(`wanted.type.${type}`)}
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}

function More({ shell: { t, settings }, look, prefs, save }: FormProps) {
  const asIs = (text: string): string => text;
  return (
    <details>
      <summary className={`min-h-[30px] cursor-pointer text-ink2 ${look.chip}`}>{t("wanted.more")}</summary>
      <div className="flex flex-col gap-5 pt-3">
        <fieldset>
          <legend className={`float-start w-full pb-1.5 ${look.name}`}>{t("discover.within")}</legend>
          <div className="clear-both flex flex-wrap gap-1.5">
            {ages.map((days) => (
              <button
                key={days}
                type="button"
                aria-pressed={prefs.freshness_days === days}
                onClick={() => save({ freshness_days: days })}
                className={`${pill} ${look.chip} ${chosen(prefs.freshness_days === days, look.chosen)}`}
              >
                {days === null ? t("discover.any") : daysWords(settings.language, days)}
              </button>
            ))}
          </div>
        </fieldset>
        <Picker
          t={t}
          look={look}
          name={t("wanted.companies")}
          hint={t("wanted.add_company")}
          items={prefs.exclude_companies}
          words={asIs}
          typed={asIs}
          put={(exclude_companies) => save({ exclude_companies })}
        />
        <Picker
          t={t}
          look={look}
          name={t("wanted.words")}
          hint={t("wanted.add_word")}
          items={prefs.exclude_keywords}
          words={asIs}
          typed={asIs}
          put={(exclude_keywords) => save({ exclude_keywords })}
        />
      </div>
    </details>
  );
}

/**
 * What the user looks for, which every scan applies. In Settings it is a card, and the last title stays in place.
 * In onboarding it fills the open step in 2 columns, and the step waits for a title. `noReader` says why no AI model
 * can suggest titles, and takes the place of the button that asks one.
 */
export function Wanted({ shell, store, models, fix, inOnboarding = false, noReader }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const known = useSyncExternalStore(models.subscribe, models.read);
  const reader = readerOf(known);
  const refused = known.phase === "kept" && reader === null ? known.providers.find(isRefused) : undefined;
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") {
    return <Failure t={t} title={t("wanted.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  }
  const { prefs, unsaved } = state;
  const look = inOnboarding ? inStep : inSettings;
  const form: FormProps = { shell, look, prefs, save: store.save };
  const read = new Set(prefs.suggested?.titles.map((title) => title.toLowerCase()));
  const fromResume = prefs.titles.filter((title) => read.has(title.toLowerCase())).length;
  const column = inOnboarding ? "flex min-w-0 flex-col gap-3.5" : "contents";
  return (
    <>
      {unsaved && !inOnboarding && <Failure t={t} title={t("wanted.unsaved")} error={unsaved.error} again={t("unsaved.retry")} retry={unsaved.retry} />}
      <div className={inOnboarding ? "flex flex-col gap-3.5" : "flex shrink-0 flex-col gap-5 rounded-2xl bg-panel p-5 shadow-cardSh"}>
        <div className={inOnboarding ? "grid grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)] gap-[22px]" : "contents"}>
          <div className={column}>
            <div className="flex flex-col gap-2.5">
              <Picker
                t={t}
                look={look}
                name={t("wanted.titles")}
                hint={t("wanted.add_title")}
                note={
                  fromResume > 0 && (
                    <p className={`flex items-center gap-1 ${look.line}`}>
                      <Icon name="spark" size={12} />
                      {t("wanted.from_resume", { number: fromResume })}
                    </p>
                  )
                }
                splits
                needsWord
                items={prefs.titles}
                words={(title) => title}
                typed={(text) => text}
                find={findTitles}
                needsOne={inOnboarding ? undefined : t("error.no_title")}
                put={(titles) => store.save({ titles })}
              />
              <Suggested shell={shell} look={look} store={store} noReader={noReader} payer={reader?.payer} fix={refused && { words: fixWords(t, refused), go: fix }} state={state} />
            </div>
            <div className="flex flex-col gap-1.5">
              <Picker
                t={t}
                look={look}
                name={t("wanted.places")}
                hint={t("wanted.add_place")}
                items={prefs.places}
                words={(place) => placeName(t, place)}
                typed={(label): WantedPlace => ({ geonames_id: null, label, kind: "typed" })}
                find={(text) => findPlaces(t, text)}
                suggestsFirst
                put={(places) => store.save({ places })}
              />
              {prefs.places.length === 0 && <p className={look.line}>{t("wanted.any_place")}</p>}
            </div>
          </div>
          <div className={column}>
            <Workplaces {...form} />
            <Pay
              shell={shell}
              look={look}
              name={t("wanted.pay")}
              amountName={t("wanted.amount")}
              line={t("wanted.pay_line")}
              pay={prefs.pay_floor}
              least={1}
              currency={prefs.default_currency}
              keep={(pay_floor) => store.save({ pay_floor })}
            />
          </div>
        </div>
        <JobTypes {...form} />
        <More {...form} />
      </div>
    </>
  );
}
