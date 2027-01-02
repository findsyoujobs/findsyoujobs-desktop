import { useSyncExternalStore } from "react";
import type { SendAction, SentAct, Settled } from "../api/types";
import { Casey } from "../Casey";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import { cell, head } from "../referrals/looks";
import { Pick } from "../Select";
import type { Ready } from "../shell";
import { type ActivityStore, type Filter, pageSize } from "./store";
import { happened, proof, startedBy, wentTo } from "./words";

const actions = ["submit", "invite_with_note", "invite", "message"] as const satisfies readonly SendAction[];
const ends = ["sent", "not_confirmed", "not_sent"] as const satisfies readonly Settled[];
const looks: Readonly<Record<Settled, { pill: string; dot: string }>> = {
  sent: { pill: "bg-goodSoft text-goodInk", dot: "bg-good" },
  not_confirmed: { pill: "bg-fill text-ink2", dot: "bg-mute" },
  not_sent: { pill: "bg-fill text-ink2", dot: "bg-mute" },
};
const turn = "min-h-[34px] rounded-[9px] bg-panel px-3.5 text-13 font-semibold shadow-flat aria-disabled:opacity-50";
const main = "min-h-[38px] rounded-[10px] bg-acc px-4 text-13.5 font-bold text-white";

export type Opens = { application: (id: string) => void; applications: () => void; referrals: () => void };
type Props = { shell: Ready; store: ActivityStore; opens: Opens };

function End({ shell: { t }, settled }: { shell: Ready; settled: Settled }) {
  const { pill, dot } = looks[settled];
  const why = settled === "not_confirmed" ? t("activity.never_twice") : "";
  return (
    <Hint words={why}>
      {(id) => (
        <span aria-describedby={id} tabIndex={why === "" ? undefined : 0} className={`-mt-[3px] inline-flex min-h-[22px] items-center gap-1.5 rounded-full align-top px-[9px] text-11.5 font-bold whitespace-nowrap ${pill}`}>
          <span className={`size-[7px] rounded-full ${dot}`} />
          {t(`activity.settled.${settled}`)}
        </span>
      )}
    </Hint>
  );
}

function What({ shell: { t }, act, site, opens }: { shell: Ready; act: SentAct; site: string | null; opens: Opens }) {
  const { action, application_id } = act;
  const words = (
    <>
      <span className="block text-13.5 font-semibold">{t(`activity.action.${action}`)}</span>
      <span className="mt-[3px] block text-start text-11.5 font-medium text-mute">
        <bdi>{wentTo(act, site)}</bdi>
      </span>
    </>
  );
  if (application_id === null) return words;
  const isForm = action === "submit";
  return (
    <Hint words={t(isForm ? "activity.opens_application" : "activity.opens_referrals")}>
      {(id) => (
        <button type="button" aria-describedby={id} onClick={() => (isForm ? opens.application(application_id) : opens.referrals())} className="w-full text-start">
          {words}
        </button>
      )}
    </Hint>
  );
}

function Lines({ shell, sends, site, opens }: { shell: Ready; sends: readonly SentAct[]; site: string | null; opens: Opens }) {
  const { t, settings } = shell;
  return (
    <div className="shrink-0 overflow-x-auto rounded-xl bg-panel shadow-cardSh">
      <table aria-label={t("activity.sends")} className="w-full min-w-[720px] table-fixed border-collapse">
        <thead className="bg-fill text-ink3">
          <tr>
            <th scope="col" className={`${head} w-[28%]`}>{t("activity.head.action")}</th>
            <th scope="col" className={`${head} w-[13%]`}>{t("activity.head.who")}</th>
            <th scope="col" className={`${head} w-[14%]`}>{t("activity.head.when")}</th>
            <th scope="col" className={`${head} w-[15%]`}>{t("activity.head.settled")}</th>
            <th scope="col" className={`${head} w-[30%]`}>{t("activity.head.proof")}</th>
          </tr>
        </thead>
        <tbody>
          {sends.map((act) => (
            <tr key={act.id} className="border-t border-line">
              <th scope="row" className={cell}>
                <What shell={shell} act={act} site={site} opens={opens} />
              </th>
              <td className={`${cell} text-12.5 text-ink2`}>{startedBy(shell, act)}</td>
              <td className={`${cell} text-12.5`}>{happened(settings, act.sent_at)}</td>
              <td className={cell}>
                <End shell={shell} settled={act.settled} />
              </td>
              <td dir="auto" className={`${cell} text-12.5 leading-1.45 text-ink2`}>{proof(shell, act, site)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Filters({ shell: { t }, filter, look }: { shell: Ready; filter: Filter; look: ActivityStore["look"] }) {
  return (
    <div className="mt-3.5 flex flex-wrap items-center gap-2.5 pe-[18px]">
      <Pick words={t("activity.head.action")} value={filter.action ?? ""} pick={(action) => look({ action: actions.find((one) => one === action) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {actions.map((action) => (
          <option key={action} value={action}>
            {t(`activity.action.${action}`)}
          </option>
        ))}
      </Pick>
      <Pick words={t("activity.head.settled")} value={filter.settled ?? ""} pick={(settled) => look({ settled: ends.find((one) => one === settled) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {ends.map((settled) => (
          <option key={settled} value={settled}>
            {t(`activity.settled.${settled}`)}
          </option>
        ))}
      </Pick>
    </div>
  );
}

/** The way to the other pages. A button that leads nowhere stays in the Tab order, so the keyboard keeps its place. */
function Pages({ shell: { t, settings }, store, offset, total }: { shell: Ready; store: ActivityStore; offset: number; total: number }) {
  const number = (value: number): string => count(settings.language, value);
  const end = offset + pageSize;
  const ways = [
    ["newer", offset === 0, store.newer],
    ["older", end >= total, store.older],
  ] as const;
  return (
    <div className="-ms-[18px] flex shrink-0 items-center gap-2.5 border-t border-line py-[11px] ps-[18px] pe-[110px]">
      <p role="status" className="flex-1 text-12.5 text-ink3">
        {t("activity.range", { from: number(offset + 1), to: number(Math.min(end, total)), total: number(total) })}
      </p>
      {ways.map(([way, isOff, go]) => (
        <button key={way} type="button" aria-disabled={isOff} onClick={isOff ? undefined : go} className={turn}>
          {t(`activity.${way}`)}
        </button>
      ))}
    </div>
  );
}

function Skeleton() {
  return (
    <div className="shrink-0 overflow-hidden rounded-xl bg-panel shadow-cardSh">
      <div className="h-[34px] bg-fill" />
      {Array.from({ length: 6 }, (_, at) => (
        <div key={at} className="flex items-center gap-6 border-t border-line px-3 py-4">
          <span className="h-2.5 w-[180px] rounded-[5px] bg-fill" />
          <span className="h-2.5 w-[60px] rounded-[5px] bg-fill" />
          <span className="h-2.5 w-[80px] rounded-[5px] bg-fill" />
          <span className="ms-auto h-2.5 w-[200px] rounded-[5px] bg-fill" />
        </div>
      ))}
    </div>
  );
}

/** Everything that went out under the candidate's name, who started it, how it settled and what proves it. */
export function Activity({ shell, store, opens }: Props) {
  const { t } = shell;
  const { filter, offset, page, unread } = useSyncExternalStore(store.subscribe, store.read);
  const isFiltered = filter.action !== null || filter.settled !== null;
  const isEmpty = page?.total === 0 && !isFiltered;
  const hasPages = page !== undefined && page.total > pageSize;
  return (
    <main aria-busy={page === undefined && unread === undefined} className="flex min-h-0 min-w-0 flex-col ps-[18px] pt-[18px]">
      <h1 className="text-26 font-extrabold tracking-title">{t("nav.activity")}</h1>
      {(page || isFiltered) && !isEmpty && <Filters shell={shell} filter={filter} look={store.look} />}
      <div key={offset} className={`mt-2 flex min-h-0 flex-1 flex-col scroll-pane gap-3 pe-2 pt-1 ${hasPages ? "pb-12" : "pb-casey"}`}>
        {unread && <Failure t={t} title={t("activity.unread")} error={unread.error} again={t("failed.retry")} retry={store.refresh} />}
        {page === undefined && unread === undefined && <Skeleton />}
        {isEmpty && (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
            <Casey width={104} />
            <h2 className="text-17 font-extrabold">{t("activity.empty")}</h2>
            <button type="button" onClick={opens.applications} className={main}>
              {t("activity.open_applications")}
            </button>
          </div>
        )}
        {page?.total === 0 && isFiltered && (
          <div className="flex items-center gap-3">
            <p className="text-13.5 text-ink3">{t("activity.no_match")}</p>
            <button type="button" onClick={() => store.look({ action: null, settled: null })} className={turn}>
              {t("discover.clear")}
            </button>
          </div>
        )}
        {page && page.total > 0 && <Lines shell={shell} sends={page.sends} site={page.site} opens={opens} />}
      </div>
      {hasPages && <Pages shell={shell} store={store} offset={offset} total={page.total} />}
    </main>
  );
}
