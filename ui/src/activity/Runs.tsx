import type { RunEnd, RunLine, Runs as Page } from "../api/types";
import { lasted, soon } from "../discover/words";
import { cell, head } from "../referrals/looks";
import { Pick } from "../Select";
import type { Ready } from "../shell";
import { Spend } from "../usage/Spend";
import { List, Pill, Table, type Tone, What } from "./List";
import { type End, type Group, groupOf, type ListStore, type RunsFilter } from "./store";
import { about, groupWords, startedBy } from "./words";

const groups = ["discover", "applications", "referrals", "mailbox", "casey", "models"] as const satisfies readonly Group[];
const ends = ["working", "done", "unfinished"] as const satisfies readonly End[];
const tones = { working: "acc", needs_you: "warn", not_confirmed: "mute", tested: "mute", done: "good", stopped: "mute", interrupted: "mute", failed: "bad" } as const satisfies Record<RunEnd, Tone>;
const wide = "max-[1100px]:hidden";
const number = "text-end!";

type Opens = { application: (id: string) => void; referrals: () => void };
type Props = { shell: Ready; store: ListStore<RunsFilter, Page>; opens: Opens; scan: () => void };

function wayTo({ kind, application_id }: RunLine, opens: Opens): { hint: "activity.opens_application" | "activity.opens_referrals"; open: (() => void) | undefined } {
  if (groupOf[kind] === "referrals") return { hint: "activity.opens_referrals", open: opens.referrals };
  return { hint: "activity.opens_application", open: application_id === null ? undefined : () => opens.application(application_id) };
}

function Line({ shell, line, site, opens }: { shell: Ready; line: RunLine; site: string | null; opens: Opens }) {
  const { t, settings } = shell;
  const { kind, at, took_ms, ended, code, used } = line;
  const { hint, open } = wayTo(line, opens);
  const hasCost = used.paid + used.plan + used.local + used.unpriced > 0;
  return (
    <tr className="border-t border-line">
      <th scope="row" className={cell}>
        <What words={t(`activity.kind.${kind}`, { site })} about={about(shell, line)} hint={t(hint)} open={open}>
          {ended === "failed" && code !== null && <span className="mt-[3px] block text-start text-11.5 leading-1.45 font-medium text-bad">{t(`error.${code}`)}</span>}
        </What>
      </th>
      <td className={`${cell} text-12.5 text-ink2`}>{startedBy(shell, line.started_by)}</td>
      <td className={`${cell} text-12.5`}>{soon(settings.language, at)}</td>
      <td className={`${cell} ${wide} ${number} text-12.5`}>{took_ms !== null && lasted(settings.language, took_ms, "narrow")}</td>
      <td className={`${cell} ${number} text-12.5`}>{hasCost && <Spend shell={shell} used={used} />}</td>
      <td className={cell}>
        <Pill tone={tones[ended]} words={t(`activity.ended.${ended}`)} why={ended === "not_confirmed" ? t("activity.never_twice") : ""} />
      </td>
    </tr>
  );
}

/** What the app did, who started it, how long it took, what it cost and how it ended. */
export function Runs({ shell, store, opens, scan }: Props) {
  const { t } = shell;
  const filters = ({ kind, ended }: RunsFilter) => (
    <>
      <Pick words={t("activity.of_kind")} value={kind ?? ""} pick={(picked) => store.look({ kind: groups.find((one) => one === picked) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {groups.map((group) => (
          <option key={group} value={group}>
            {t(groupWords[group])}
          </option>
        ))}
      </Pick>
      <Pick words={t("activity.head.ended")} value={ended ?? ""} pick={(picked) => store.look({ ended: ends.find((one) => one === picked) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {ends.map((end) => (
          <option key={end} value={end}>
            {t(`activity.ended.${end}`)}
          </option>
        ))}
      </Pick>
    </>
  );
  const heads = (
    <>
      <th scope="col" className={`${head} w-[32%]`}>{t("activity.head.ran")}</th>
      <th scope="col" className={`${head} w-[14%]`}>{t("activity.head.who")}</th>
      <th scope="col" className={`${head} w-[15%]`}>{t("activity.head.started")}</th>
      <th scope="col" className={`${head} ${wide} ${number} w-[11%]`}>{t("activity.head.took")}</th>
      <th scope="col" className={`${head} ${number} w-[12%]`}>{t("activity.head.cost")}</th>
      <th scope="col" className={`${head} w-[16%]`}>{t("activity.head.ended")}</th>
    </>
  );
  return (
    <List shell={shell} store={store} unread={t("activity.runs_unread")} empty={{ words: t("activity.no_runs"), action: t("discover.scan"), press: scan }} filters={filters}>
      {({ lines, site }) => (
        <Table name={t("activity.head.ran")} heads={heads}>
          {lines.map((line) => (
            <Line key={line.id} shell={shell} line={line} site={site} opens={opens} />
          ))}
        </Table>
      )}
    </List>
  );
}
