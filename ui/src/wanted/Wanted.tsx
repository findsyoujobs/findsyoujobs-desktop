import { useId, useState, useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { ErrorCode, JobType, Prefs, PrefsPatch, TitlesCall, WantedPlace, WantedWorkplace } from "../api/types";
import { daysWords } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { chosen, pill } from "../pill";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { because, goesOn, joined } from "../usage/holds";
import { amountOf, amountWords } from "./pay";
import { Picker } from "./Picker";
import { findPlaces, findTitles, type Kept, placeName, type WantedStore } from "./store";

const workplaces = ["remote", "hybrid", "onsite"] as const satisfies readonly WantedWorkplace[];
const jobTypes = ["full_time", "part_time", "contract", "temporary", "internship", "volunteer", "per_diem", "other"] as const satisfies readonly JobType[];
const ages = [null, 1, 3, 7, 14, 30] as const satisfies readonly Prefs["freshness_days"][];
const nothingToAsk: readonly (ErrorCode | undefined)[] = ["no_model", "no_resume"];
const examplePay = 60_000;
const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-[13px] text-[13px] font-semibold shadow-flat disabled:opacity-50";
const field = "h-[34px] w-full rounded-[9px] bg-fill px-3 text-[13px]";
const heading = "text-[13px] font-bold";
const small = "text-[12px] leading-[1.45] text-mute";

type FormProps = { shell: Ready; prefs: Prefs; save: (patch: PrefsPatch) => void };

/** `all` with `item` turned on or off, in the order of `all`. */
function turned<T>(all: readonly T[], on: readonly T[], item: T): T[] {
  return all.filter((other) => (other === item) !== on.includes(other));
}

function Ask({ shell: { t }, words, suggest }: { shell: Ready; words: string; suggest: () => void }) {
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1.5">
      <button type="button" onClick={suggest} className={`${quiet} flex items-center gap-1.5`}>
        <Icon name="spark" size={14} />
        {words}
      </button>
      <p className={`min-w-0 flex-[1_1_200px] ${small}`}>{t("wanted.cost")}</p>
    </div>
  );
}

/** What the call for titles cost, by the app's ledger. */
function Paid({ shell: { t, settings }, asked: { model, cost_usd, cost_source, state } }: { shell: Ready; asked: TitlesCall }) {
  if (cost_source === null) return null;
  const read = model !== null && state === "succeeded" ? `${t("wanted.read", { model })} ` : "";
  const cost = cost_usd === null ? "" : dollars(settings.language, cost_usd);
  return <p className={small}>{`${read}${t(`wanted.paid.${cost_source}`, { cost })}`}</p>;
}

function NoTitles({ shell, store, error, line }: { shell: Ready; store: WantedStore; error: unknown; line?: string | undefined }) {
  const { t } = shell;
  if (error instanceof CoreError && nothingToAsk.includes(error.code)) {
    return <p role="status" className={small}>{`${t(`error.${error.code}`)} ${t("wanted.by_hand")}`}</p>;
  }
  return <Failure t={t} title={t("wanted.failed")} holds={t("wanted.by_hand")} error={error} line={line} again={t("failed.retry")} retry={store.suggest} />;
}

/** The titles the user's AI model finds in their resume: how the call goes, what it cost, and what to add. */
function Suggested({ shell, store, state: { prefs, unasked } }: { shell: Ready; store: WantedStore; state: Kept }) {
  const { t } = shell;
  const { titles_call: asked, suggested } = prefs;
  if (unasked) return <NoTitles shell={shell} store={store} error={unasked.error} />;
  if (asked?.waits_for) {
    return <p role="status" className="text-[12.5px] leading-[1.45] font-semibold text-warnInk">{joined(because(shell, asked.waits_for), goesOn(shell, asked.waits_for))}</p>;
  }
  if (asked?.state === "queued" || asked?.state === "running") {
    return (
      <p role="status" className="flex items-center gap-1.5 text-[12.5px] font-semibold text-accText">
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
        <NoTitles shell={shell} store={store} error={error} line={error_code === null ? t("wanted.interrupted") : undefined} />
        <Paid shell={shell} asked={asked} />
      </>
    );
  }
  if (suggested === null) return <Ask shell={shell} words={t("wanted.suggest")} suggest={store.suggest} />;
  const taken = new Set(prefs.titles.map((title) => title.toLowerCase()));
  const rest = suggested.titles.filter((title) => !taken.has(title.toLowerCase()));
  return (
    <>
      {rest.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className={small}>{t("wanted.suggested")}</p>
          <ul aria-label={t("wanted.suggested")} className="flex flex-wrap gap-1.5">
            {rest.map((title) => (
              <li key={title} className="max-w-full">
                <button
                  type="button"
                  aria-label={t("wanted.add", { name: title })}
                  onClick={() => store.save({ titles: [...prefs.titles, title] })}
                  className={`${pill} flex items-center gap-1.5 ${chosen(false)}`}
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
      {asked && <Paid shell={shell} asked={asked} />}
      {suggested.is_old && (
        <>
          <p className={small}>{t("wanted.old")}</p>
          <Ask shell={shell} words={t("wanted.again")} suggest={store.suggest} />
        </>
      )}
    </>
  );
}

function Pay({ shell: { t, settings, countries }, prefs: { pay_floor, default_currency }, save }: FormProps) {
  const id = useId();
  const [picked, setPicked] = useState<string>();
  const [isWrong, setIsWrong] = useState(false);
  const currency = pay_floor?.currency ?? picked ?? default_currency ?? "";
  const shown = pay_floor === null ? "" : amountWords(settings, pay_floor.amount);
  const currencies = [...new Set(countries.map((country) => country.currency))].sort();

  function keep(text: string): void {
    const amount = amountOf(text);
    setIsWrong(amount === undefined);
    if (amount === undefined || amount === (pay_floor?.amount ?? null)) return;
    save({ pay_floor: amount === null ? null : { amount, currency } });
  }

  function pick(next: string): void {
    setPicked(next);
    if (pay_floor !== null) save({ pay_floor: { ...pay_floor, currency: next } });
  }

  return (
    <fieldset className="flex flex-col gap-1.5">
      <legend className={`float-start pb-1.5 ${heading}`}>{t("wanted.pay")}</legend>
      <div className="clear-both flex items-center gap-1.5">
        <div className="w-[92px] shrink-0">
          <Select name={t("wanted.currency")} value={currency} pick={pick}>
            {currency === "" && <option value="" disabled />}
            {currencies.map((code) => (
              <option key={code} value={code}>
                {code}
              </option>
            ))}
          </Select>
        </div>
        <input
          key={shown}
          type="text"
          inputMode="numeric"
          autoComplete="off"
          aria-label={t("wanted.amount")}
          aria-invalid={isWrong}
          aria-describedby={id}
          disabled={currency === ""}
          defaultValue={shown}
          onBlur={({ target }) => keep(target.value)}
          onKeyDown={({ key, currentTarget }) => {
            if (key === "Enter") currentTarget.blur();
          }}
          className={field}
        />
        <span className="shrink-0 text-[13px] text-mute">{t("wanted.a_year")}</span>
      </div>
      <p id={id} role={isWrong ? "alert" : undefined} className={isWrong ? "text-[12px] leading-[1.45] text-bad" : small}>
        {isWrong ? t("wanted.pay_wrong", { example: amountWords(settings, examplePay) }) : t("wanted.pay_line")}
      </p>
    </fieldset>
  );
}

function Workplaces({ shell: { t }, prefs, save }: FormProps) {
  return (
    <fieldset>
      <legend className={`float-start w-full pb-1.5 ${heading}`}>{t("discover.where")}</legend>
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
              className={`${pill} flex items-center gap-1.5 ${chosen(on)}`}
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

function JobTypes({ shell: { t }, prefs, save }: FormProps) {
  return (
    <fieldset>
      <legend className="float-start w-full pb-2">
        <span className={heading}>{t("wanted.types")}</span> <span className={small}>{t("wanted.types_line")}</span>
      </legend>
      <div className="clear-both grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-3.5 gap-y-1.5">
        {jobTypes.map((type) => {
          const on = prefs.job_types.includes(type);
          return (
            <label key={type} className="flex min-h-[30px] items-center gap-2 text-[13px] font-semibold">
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

function More({ shell: { t, settings }, prefs, save }: FormProps) {
  const asIs = (text: string): string => text;
  return (
    <details>
      <summary className="min-h-[30px] cursor-pointer text-[13px] font-semibold text-ink2">{t("wanted.more")}</summary>
      <div className="flex flex-col gap-5 pt-3">
        <fieldset>
          <legend className={`float-start w-full pb-1.5 ${heading}`}>{t("discover.within")}</legend>
          <div className="clear-both flex flex-wrap gap-1.5">
            {ages.map((days) => (
              <button
                key={days}
                type="button"
                aria-pressed={prefs.freshness_days === days}
                onClick={() => save({ freshness_days: days })}
                className={`${pill} ${chosen(prefs.freshness_days === days)}`}
              >
                {days === null ? t("discover.any") : daysWords(settings.language, days)}
              </button>
            ))}
          </div>
        </fieldset>
        <Picker
          t={t}
          name={t("wanted.companies")}
          hint={t("wanted.add_company")}
          items={prefs.exclude_companies}
          words={asIs}
          typed={asIs}
          put={(exclude_companies) => save({ exclude_companies })}
        />
        <Picker
          t={t}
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

/** What the user looks for, which every scan applies. `needsTitle` keeps the last title in place. */
export function Wanted({ shell, store, needsTitle = true }: { shell: Ready; store: WantedStore; needsTitle?: boolean }) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") {
    return <Failure t={t} title={t("wanted.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  }
  const { prefs, unsaved } = state;
  const form: FormProps = { shell, prefs, save: store.save };
  return (
    <>
      {unsaved && <Failure t={t} title={t("wanted.unsaved")} error={unsaved.error} again={t("unsaved.retry")} retry={unsaved.retry} />}
      <div className="flex shrink-0 flex-col gap-5 rounded-2xl bg-panel p-5 shadow-cardSh">
        <div className="flex flex-col gap-2.5">
          <Picker
            t={t}
            name={t("wanted.titles")}
            hint={t("wanted.add_title")}
            items={prefs.titles}
            words={(title) => title}
            typed={(text) => text}
            find={findTitles}
            needsOne={needsTitle ? t("error.no_title") : undefined}
            put={(titles) => store.save({ titles })}
          />
          <Suggested shell={shell} store={store} state={state} />
        </div>
        <div className="flex flex-col gap-1.5">
          <Picker
            t={t}
            name={t("wanted.places")}
            hint={t("wanted.add_place")}
            items={prefs.places}
            words={(place) => placeName(t, place)}
            typed={(label): WantedPlace => ({ geonames_id: null, label, kind: "typed" })}
            find={(text) => findPlaces(t, text)}
            put={(places) => store.save({ places })}
          />
          {prefs.places.length === 0 && <p className={small}>{t("wanted.any_place")}</p>}
        </div>
        <Workplaces {...form} />
        <Pay {...form} />
        <JobTypes {...form} />
        <More {...form} />
      </div>
    </>
  );
}
