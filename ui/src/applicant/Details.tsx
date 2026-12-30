import { type HTMLInputTypeAttribute, type ReactNode, useId, useSyncExternalStore } from "react";
import type { Facts, Notice, RightToWork, WorkRight } from "../api/types";
import { byName, countryName } from "../countries";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { Pay } from "../wanted/Pay";
import { Questions } from "./Questions";
import type { ApplicantStore, Known } from "./store";

type Text = Exclude<{ [Name in keyof Facts]: Facts[Name] extends string ? Name : never }[keyof Facts], "country">;
type Props = { shell: Ready; store: ApplicantStore; known: Known };

const types: Partial<Record<Text, HTMLInputTypeAttribute>> = { email: "email", phone: "tel", linkedin: "url", github: "url", website: "url" };
const rights = ["unrestricted", "sponsorship_later", "sponsorship_now"] as const satisfies readonly RightToWork[];
const notices = ["available", "working", "serving"] as const satisfies readonly Notice["type"][];
const mostNoticeDays = 730;
const field = "h-[34px] w-full rounded-[9px] bg-fill px-3 text-[13px] placeholder:text-ink3";
const unsaid = "text-[12px] leading-[1.45] font-semibold text-warnInk";
const small = "text-[12px] leading-[1.45] text-mute";

function Group({ name, children }: { name: string; children: ReactNode }) {
  return (
    <fieldset className="shrink-0 rounded-2xl bg-panel p-5 shadow-cardSh">
      <legend className="float-start pb-3 text-[14.5px] font-bold">{name}</legend>
      <div className="clear-both grid grid-cols-[repeat(auto-fill,minmax(220px,1fr))] gap-x-3.5 gap-y-3">{children}</div>
    </fieldset>
  );
}

function Typed({ shell: { t }, store, known: { applicant, refused }, name }: Props & { name: Text }) {
  const id = useId();
  const { facts, from_resume } = applicant;
  const wrong = refused.get(name);
  const shown = wrong?.typed ?? facts[name];
  return (
    <div className="flex flex-col gap-1.5 text-[13px]">
      <label htmlFor={`${id}-field`} className="font-semibold">
        {t(`applicant.${name}`)}
      </label>
      <input
        key={shown}
        id={`${id}-field`}
        type={types[name] ?? "text"}
        dir="auto"
        autoComplete="off"
        maxLength={200}
        placeholder={from_resume[name]}
        aria-invalid={wrong !== undefined}
        aria-describedby={wrong && id}
        defaultValue={shown}
        onBlur={({ target }) => {
          const typed = target.value.trim();
          if (typed !== shown) store.save({ [name]: typed });
        }}
        onKeyDown={({ key, currentTarget }) => {
          if (key === "Enter") currentTarget.blur();
        }}
        className={`${field} font-medium`}
      />
      {wrong && (
        <p id={id} role="alert" className="text-[12px] leading-[1.45] text-bad">
          {joined(t("applicant.refused"), t(`error.${wrong.code}`))}
        </p>
      )}
    </div>
  );
}

function Right({ shell: { t, settings }, store, known, work: { country, right: given } }: Props & { work: WorkRight }) {
  const id = useId();
  const { work_rights } = known.applicant.facts;
  const name = countryName(settings.language, country);
  return (
    <li className="flex flex-wrap items-center gap-2">
      <span className="min-w-0 flex-[1_1_140px] text-[13px] font-semibold">{name}</span>
      <div className="min-w-0 flex-[2_1_240px]">
        <Select
          name={name}
          describedBy={given === null ? id : undefined}
          value={given ?? ""}
          pick={(picked) => store.save({ work_rights: work_rights.map((one) => (one.country === country ? { country, right: picked as RightToWork } : one)) })}
        >
          {given === null && (
            <option value="" disabled>
              {t("applicant.pick")}
            </option>
          )}
          {rights.map((one) => (
            <option key={one} value={one}>
              {t(`applicant.right.${one}`)}
            </option>
          ))}
        </Select>
      </div>
      <button
        type="button"
        aria-label={t("wanted.remove", { name })}
        onClick={() => store.save({ work_rights: work_rights.filter((one) => one.country !== country) })}
        className="grid size-[34px] shrink-0 place-items-center rounded-[9px] bg-fill text-ink2"
      >
        <Icon name="x" size={14} />
      </button>
      {given === null && (
        <p id={id} className={`basis-full ${unsaid}`}>
          {t("applicant.right_missing")}
        </p>
      )}
    </li>
  );
}

function Rights({ shell, store, known }: Props) {
  const { t, settings, countries } = shell;
  const { work_rights } = known.applicant.facts;
  const others = byName(settings.language, countries).filter(({ code }) => work_rights.every(({ country }) => country !== code));
  return (
    <fieldset className="shrink-0 rounded-2xl bg-panel p-5 shadow-cardSh">
      <legend className="float-start pb-1.5 text-[14.5px] font-bold">{t("applicant.rights")}</legend>
      <p className={`clear-both pb-3 ${small}`}>{t("applicant.rights_line")}</p>
      <ul className="flex flex-col gap-2">
        {work_rights.map((work) => (
          <Right key={work.country} shell={shell} store={store} known={known} work={work} />
        ))}
        <li>
          <Select name={t("applicant.add_country")} value="" pick={(country) => store.save({ work_rights: [...work_rights, { country, right: null }] })}>
            <option value="" disabled>
              {t("applicant.add_country")}
            </option>
            {others.map(({ code, name }) => (
              <option key={code} value={code}>
                {name}
              </option>
            ))}
          </Select>
        </li>
      </ul>
    </fieldset>
  );
}

function NoticeFields({ shell: { t }, store, known }: Props) {
  const id = useId();
  const { notice } = known.applicant.facts;
  const held = known.refused.get("notice")?.typed;
  const isWrong = held !== undefined;
  const days = notice?.type === "working" ? notice.days : null;
  const lastDay = notice?.type === "serving" ? notice.last_day : null;
  const shown = held ?? String(days ?? lastDay ?? "");
  const isMissing = (notice?.type === "working" && days === null) || (notice?.type === "serving" && lastDay === null);
  const missing = t(notice?.type === "serving" ? "applicant.last_day_missing" : "applicant.days_missing");
  const wrong = notice?.type === "serving" ? missing : t("applicant.days_wrong", { most: mostNoticeDays });
  const describedBy = isWrong || isMissing ? `${id}-line` : undefined;

  function pick(type: string): void {
    const picked: Record<string, Notice> = {
      available: { type: "available" },
      working: { type: "working", days: null },
      serving: { type: "serving", last_day: null },
    };
    store.save({ notice: picked[type] ?? null });
  }

  function keep(input: HTMLInputElement, said: Notice): void {
    if (!input.checkValidity()) store.hold("notice", input.value);
    else if (isWrong || input.value !== shown) store.save({ notice: said });
  }

  return (
    <div className="flex flex-col gap-1.5">
      <p id={id} className="text-[13px] font-semibold">
        {t("applicant.notice")}
      </p>
      <Select labelledBy={id} value={notice?.type ?? ""} pick={pick}>
        <option value="">{t("applicant.not_said")}</option>
        {notices.map((one) => (
          <option key={one} value={one}>
            {t(`applicant.notice_is.${one}`)}
          </option>
        ))}
      </Select>
      {notice?.type === "working" && (
        <label className="flex items-center gap-2 text-[13px]">
          <input
            key={shown}
            type="number"
            min={0}
            max={mostNoticeDays}
            step={1}
            aria-invalid={isWrong}
            aria-describedby={describedBy}
            defaultValue={shown}
            onBlur={({ target }) => keep(target, { type: "working", days: target.value === "" ? null : target.valueAsNumber })}
            className={`${field} max-w-[92px]`}
          />
          {t("applicant.days")}
        </label>
      )}
      {notice?.type === "serving" && (
        <label className="flex flex-wrap items-center gap-2 text-[13px]">
          {t("applicant.last_day")}
          <input
            key={shown}
            type="date"
            min="1970-01-01"
            max="2200-12-31"
            aria-invalid={isWrong}
            aria-describedby={describedBy}
            defaultValue={shown}
            onBlur={({ target }) => keep(target, { type: "serving", last_day: target.value || null })}
            className={`${field} max-w-[160px]`}
          />
        </label>
      )}
      {describedBy && (
        <p id={describedBy} role={isWrong ? "alert" : undefined} className={isWrong ? "text-[12px] leading-[1.45] text-bad" : unsaid}>
          {isWrong ? joined(t("applicant.refused"), wrong) : missing}
        </p>
      )}
    </div>
  );
}

function Country({ shell: { t, settings, countries }, store, known }: Props) {
  const id = useId();
  return (
    <div className="flex flex-col gap-1.5">
      <p id={id} className="text-[13px] font-semibold">
        {t("applicant.country")}
      </p>
      <Select labelledBy={id} value={known.applicant.facts.country} pick={(country) => store.save({ country })}>
        <option value="">{t("applicant.not_said")}</option>
        {byName(settings.language, countries).map(({ code, name }) => (
          <option key={code} value={code}>
            {name}
          </option>
        ))}
      </Select>
    </div>
  );
}

function Shown({ shell, store, known }: Props) {
  const { t, settings, countries } = shell;
  const { unsaved, unanswered, sent, applicant } = known;
  const { facts, questions } = applicant;
  const home = countries.find(({ code }) => code === (facts.country || settings.country));
  const typed = (names: readonly Text[]): ReactNode => names.map((name) => <Typed key={name} shell={shell} store={store} known={known} name={name} />);
  return (
    <>
      <p className="text-[13px] leading-[1.5] text-ink2">{t("applicant.line")}</p>
      {unsaved && <Failure t={t} title={t("applicant.unsaved")} error={unsaved.error} again={t("unsaved.retry")} retry={unsaved.retry} />}
      {questions.length > 0 && (
        <section aria-labelledby="questions" className="flex shrink-0 flex-col gap-3 rounded-2xl bg-panel p-5 shadow-cardSh">
          <h3 id="questions" className="text-[14.5px] font-bold">
            {t("applicant.questions")}
          </h3>
          <p className={small}>{t("applicant.questions_line")}</p>
          {unanswered && <Failure t={t} title={t("applicant.unanswered")} error={unanswered.error} again={t("unsaved.retry")} retry={unanswered.retry} />}
          <Questions shell={shell} keep={store.answer} questions={questions} sent={sent} />
        </section>
      )}
      <Group name={t("applicant.you")}>{typed(["first_name", "last_name", "preferred_name", "email", "phone"])}</Group>
      <Group name={t("applicant.address")}>
        {typed(["street", "city", "region", "postal_code"])}
        <Country shell={shell} store={store} known={known} />
      </Group>
      <Group name={t("applicant.links")}>{typed(["linkedin", "github", "website"])}</Group>
      <Rights shell={shell} store={store} known={known} />
      <Group name={t("applicant.job")}>
        <NoticeFields shell={shell} store={store} known={known} />
        <Pay
          shell={shell}
          name={t("applicant.current_pay")}
          amountName={t("applicant.current_pay")}
          line={t("applicant.current_pay_line")}
          pay={facts.current_pay}
          currency={home?.currency ?? null}
          keep={(current_pay) => store.save({ current_pay })}
        />
      </Group>
    </>
  );
}

/** What forms ask that the resume does not say. */
export function Details({ shell, store }: Omit<Props, "known">) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") return <Failure t={t} title={t("applicant.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  return <Shown shell={shell} store={store} known={state} />;
}
