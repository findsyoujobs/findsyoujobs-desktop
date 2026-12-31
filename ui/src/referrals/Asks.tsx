import type { PeopleAccount } from "../api/types";
import { count } from "../discover/words";
import type { Ready } from "../shell";
import { cell, chip, head, small } from "./looks";
import type { ReferralsStore } from "./store";
import { chips, chipWords, mostInNote, nextStep, readWords, type Row, stamp } from "./words";

type Props = { shell: Ready; store: ReferralsStore; account: PeopleAccount; rows: readonly Row[]; read: (row: Row) => void };

function what({ t, settings }: Ready, { person }: Row): string {
  const [first] = person.asks;
  if (first === undefined) return "";
  if (first.kind === "message") return `"${first.text}"`;
  return first.text === "" ? t("referrals.out.bare") : t("referrals.out.noted", { number: count(settings.language, first.text.length), most: count(settings.language, mostInNote) });
}

/** Every person the app asked or will ask, with what went out and what comes next. */
export function Asks({ shell, store, account, rows, read }: Props) {
  const { t } = shell;
  return (
    <div className="shrink-0 overflow-x-auto rounded-xl bg-panel shadow-cardSh">
      <table className="w-full min-w-[900px] table-fixed border-collapse">
        <thead className="bg-fill text-ink3">
          <tr>
            <th scope="col" className={`${head} w-[22%]`}>{t("referrals.head.person_job")}</th>
            <th scope="col" className={`${head} w-[17%]`}>{t("referrals.head.state")}</th>
            <th scope="col" className={`${head} w-[35%]`}>{t("referrals.head.out")}</th>
            <th scope="col" className={`${head} w-[26%]`}>{t("referrals.head.next")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row) => {
            const { job, person } = row;
            const words = readWords(shell, person);
            const next = person.asks.find(({ state }) => state === "queued");
            const when = next === undefined ? stamp(shell, person.since) : next.goes_at !== null && t("referrals.goes_out", { when: stamp(shell, next.goes_at) });
            return (
              <tr key={`${job.application_id} ${person.contact_id}`} className="border-t border-line">
                <th scope="row" className={`${cell} font-semibold`}>
                  <span className="block text-13.5">
                    <bdi>{person.name}</bdi>
                  </span>
                  <span className="mt-[3px] block text-11.5 font-medium text-mute">
                    <bdi>{`${job.title} · ${job.company}`}</bdi>
                  </span>
                </th>
                <td className={cell}>
                  <span className={`${chip} ${chips[person.standing]}`}>{chipWords(shell, person)}</span>
                  <span className="mt-1 block text-11.5 text-mute">{when}</span>
                </td>
                <td className={cell}>
                  <span className="block text-12.5 leading-1.5 text-ink2">{what(shell, row)}</span>
                  {words !== undefined && (
                    <button type="button" aria-label={`${words}, ${person.name}`} onClick={() => read(row)} className={`mt-1.5 ${small}`}>
                      {words}
                    </button>
                  )}
                </td>
                <td className={cell}>
                  <span className="block text-12.5 leading-1.5 text-ink2">{nextStep(shell, account, row)}</span>
                  {next && (
                    <button type="button" aria-label={`${t("referrals.stop")}, ${person.name}`} onClick={() => store.stop(next.id)} className={`mt-1.5 ${small}`}>
                      {t("referrals.stop")}
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
