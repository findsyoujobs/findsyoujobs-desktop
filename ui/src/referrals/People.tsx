import { useState } from "react";
import type { ApplicationCard, JobReferral, PeopleAccount } from "../api/types";
import { standing } from "../applications/needs";
import { Avatar } from "../Avatar";
import { badgeTone } from "../discover/Score";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { cell, chip, head, small } from "./looks";
import type { ReferralsStore } from "./store";
import { chips, chipWords, isHeld, limitOn, nextStep, readWords, type Row, stamp, waitPill, whyPicked } from "./words";

type Props = { shell: Ready; store: ReferralsStore; account: PeopleAccount; cards: readonly ApplicationCard[]; jobs: readonly JobReferral[]; read: (row: Row) => void; change: () => void };

function Wait({ shell, store, job, wait, change, close }: { shell: Ready; store: ReferralsStore; job: JobReferral; wait: number; change: () => void; close: () => void }) {
  const { t, settings } = shell;
  return (
    <div className="flex gap-[11px] rounded-[14px] bg-panel px-3.5 py-[13px] shadow-cardSh">
      <span className="pt-px text-accText">
        <Icon name="clock" size={17} />
      </span>
      <div className="flex min-w-0 flex-1 flex-col gap-[7px] text-13 leading-1.55 text-ink2">
        <p className="text-13.5 font-bold text-ink">{t("referrals.wait.title", { count: wait, number: count(settings.language, wait) })}</p>
        <p>{t("referrals.wait.during")}</p>
        <p title={t("referrals.wait.tip")}>
          <b className="text-ink">{t("referrals.wait.at_once")}</b> {t("referrals.wait.for_good")}
        </p>
        <div className="flex flex-wrap gap-2 pt-0.5">
          <button
            type="button"
            onClick={() => {
              store.apply(job.application_id);
              close();
            }}
            className="min-h-8 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white"
          >
            {t("referrals.apply_now")}
          </button>
          <button type="button" onClick={change} className="min-h-8 rounded-[9px] bg-fill px-3 text-13 font-semibold">
            {t("referrals.wait.change")}
          </button>
          <button type="button" onClick={close} className="min-h-8 rounded-[9px] px-3 text-13 font-semibold text-ink3">
            {t("referrals.wait.keep")}
          </button>
        </div>
      </div>
    </div>
  );
}

function Person({ shell, account, row, read }: Pick<Props, "shell" | "account" | "read"> & { row: Row }) {
  const { t } = shell;
  const { person } = row;
  const words = readWords(shell, person);
  const degree = person.degree === 1 || person.degree === 2 || person.degree === 3 ? t(`referrals.degree.${person.degree}`) : t("referrals.not_known");
  return (
    <tr className="border-t border-line">
      <th scope="row" className={`${cell} font-semibold`}>
        <span className="block text-13.5">
          <bdi>{person.name}</bdi>
        </span>
        <span className="mt-[3px] block text-11.5 font-medium text-mute">
          <bdi>{person.headline}</bdi>
        </span>
      </th>
      <td title={t("referrals.years_tip", { site: account.site })} className={`${cell} text-13 text-mute`}>{t("referrals.not_known")}</td>
      <td className={cell}>
        <span className={`${chip} bg-fill text-ink2`}>{degree}</span>
      </td>
      <td className={`${cell} text-12.5 leading-1.5 text-ink2`}>{whyPicked(shell, person)}</td>
      <td className={cell}>
        <span className={`${chip} ${chips[person.standing]}`}>{chipWords(shell, person)}</span>
        <span className="mt-1 block text-11.5 leading-1.45 text-mute">{nextStep(shell, account, row)}</span>
        {words !== undefined && (
          <button type="button" aria-label={`${words}, ${person.name}`} onClick={() => read(row)} className={`mt-1.5 ${small}`}>
            {words}
          </button>
        )}
      </td>
    </tr>
  );
}

function Which({ shell: { t }, store, site, job }: { shell: Ready; store: ReferralsStore; site: string | null; job: JobReferral }) {
  const [isSent, setIsSent] = useState(false);
  const { company } = job;
  const title = t("referrals.which.title", { company, site });
  async function pick(handle: string | null): Promise<void> {
    setIsSent(true);
    if (!(await store.resolve(job.application_id, handle))) setIsSent(false);
  }
  return (
    <section aria-label={title} className="flex flex-col gap-2.5 rounded-[14px] border border-warnInk bg-warnSoft px-3.5 py-3">
      <h3 className="flex items-center gap-2 text-14 font-extrabold text-warnInk">
        <Icon name="help" size={17} />
        {title}
      </h3>
      <p className="text-13 leading-1.45">{t("referrals.which.line", { company })}</p>
      <ul className="flex flex-col gap-1.5">
        {job.companies.map(({ handle, name, about }) => (
          <li key={handle}>
            <button type="button" disabled={isSent} onClick={() => void pick(handle)} className="flex min-h-10 w-full flex-col items-start rounded-[9px] bg-panel px-3 py-1.5 text-start shadow-flat disabled:opacity-50">
              <span dir="auto" className="text-13.5 font-semibold">{name}</span>
              <span dir="auto" className="text-12 text-ink3">{about}</span>
            </button>
          </li>
        ))}
      </ul>
      <button type="button" disabled={isSent} onClick={() => void pick(null)} className="min-h-8 self-start rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat disabled:opacity-50">
        {t("referrals.which.none")}
      </button>
    </section>
  );
}

function Group({ shell, store, account, cards, job, read, change }: Omit<Props, "jobs"> & { job: JobReferral }) {
  const [isAsking, setIsAsking] = useState(false);
  const { t, settings } = shell;
  const card = cards.find(({ id }) => id === job.application_id);
  const work = card && standing(shell, card)?.says;
  const wait = account.settings.wait_days;
  const pill = waitPill(shell, job, wait);
  const canApply = job.applies_at !== null;
  const isUnclear = job.companies.length > 0;
  const { next_search_at: nextSearch } = account;
  const canFind = !isHeld(account) && nextSearch === null && limitOn(account, "searches") === undefined;
  return (
    <section aria-label={`${job.title}, ${job.company}`} className="flex flex-col gap-[9px]">
      <div className="flex flex-wrap items-center gap-2.5">
        <Avatar company={job.company} size="card" />
        <div className="min-w-0 wrap-anywhere">
          <h2 className="text-14.5 leading-1.3 font-bold">
            <bdi>{job.title}</bdi>
          </h2>
          <p className="text-12 text-ink3">{[job.company, job.location, t(`applications.stage.${job.stage}`), work].filter((part) => part !== undefined && part !== "").join(" · ")}</p>
        </div>
        {job.score !== null && (
          <span title={t("applications.score")} className={`grid h-6 min-w-[34px] shrink-0 place-items-center rounded-lg px-1.5 text-13 font-extrabold ${badgeTone(job.score)}`}>
            {count(settings.language, job.score)}
          </span>
        )}
        {pill && (
          <div className={`ms-auto flex min-w-0 items-center gap-[9px] rounded-full px-2.5 py-1.5 text-12.5 leading-1.3 font-semibold ${pill.tone}`}>
            <Icon name={pill.icon} size={15} />
            <span className="min-w-0">{pill.words}</span>
            {canApply && (
              <button type="button" aria-expanded={isAsking} onClick={() => setIsAsking(!isAsking)} className="min-h-[26px] shrink-0 rounded-full bg-acc px-[11px] text-12.5 font-bold whitespace-nowrap text-white">
                {t("referrals.apply_now")}
              </button>
            )}
          </div>
        )}
      </div>
      {isAsking && canApply && <Wait shell={shell} store={store} job={job} wait={wait} change={change} close={() => setIsAsking(false)} />}
      {job.people.length > 0 && (
        <div className="overflow-x-auto rounded-xl bg-panel shadow-cardSh">
          <table className="w-full min-w-[860px] table-fixed border-collapse">
            <thead className="bg-fill text-ink3">
              <tr>
                <th scope="col" className={`${head} w-[24%]`}>{t("referrals.head.person")}</th>
                <th scope="col" className={`${head} w-[10%]`}>{t("referrals.head.years")}</th>
                <th scope="col" className={`${head} w-[12%]`}>{t("referrals.head.connect")}</th>
                <th scope="col" className={`${head} w-[28%]`}>{t("referrals.head.why")}</th>
                <th scope="col" className={`${head} w-[26%]`}>{t("referrals.head.ask")}</th>
              </tr>
            </thead>
            <tbody>
              {job.people.map((person) => (
                <Person key={person.contact_id} shell={shell} account={account} row={{ job, person }} read={read} />
              ))}
            </tbody>
          </table>
        </div>
      )}
      {isUnclear && <Which shell={shell} store={store} site={account.site} job={job} />}
      {job.people.length === 0 && !job.is_searching && !isUnclear && <p className="text-13 text-ink3">{t(job.is_searched ? "referrals.found_none" : "referrals.not_searched", { company: job.company })}</p>}
      {!isUnclear && (
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <button type="button" disabled={job.is_searching || !canFind} onClick={() => store.find(job.application_id)} className="flex min-h-8 items-center gap-[7px] rounded-[9px] bg-panel px-3 text-12.5 font-semibold shadow-flat disabled:opacity-50">
            <Icon name={job.is_searching ? "clock" : "plus"} size={14} />
            {t(job.is_searching ? "referrals.finding" : "referrals.find", { company: job.company })}
          </button>
          {account.state === "connected" && nextSearch !== null && <p className="text-12 text-ink3">{t("referrals.next_search", { when: stamp(shell, nextSearch) })}</p>}
        </div>
      )}
    </section>
  );
}

export function People({ jobs, ...rest }: Props) {
  return jobs.map((job) => <Group key={job.application_id} job={job} {...rest} />);
}
