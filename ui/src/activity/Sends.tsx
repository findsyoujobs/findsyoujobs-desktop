import type { SendAction, SentAct, Sends as Page, Settled } from "../api/types";
import { soon } from "../discover/words";
import { cell, head } from "../referrals/looks";
import { Pick } from "../Select";
import type { Ready } from "../shell";
import { List, Pill, Table, type Tone, What } from "./List";
import type { ListStore, SendsFilter } from "./store";
import { proof, startedBy, wentTo } from "./words";

const actions = ["submit", "invite_with_note", "invite", "message"] as const satisfies readonly SendAction[];
const ends = ["sent", "not_confirmed", "not_sent"] as const satisfies readonly Settled[];
const tones = { sent: "good", not_confirmed: "mute", not_sent: "mute" } as const satisfies Record<Settled, Tone>;

type Opens = { application: (id: string) => void; applications: () => void; referrals: () => void };
type Props = { shell: Ready; store: ListStore<SendsFilter, Page>; opens: Opens };

function Line({ shell, act, site, opens }: { shell: Ready; act: SentAct; site: string | null; opens: Opens }) {
  const { t, settings } = shell;
  const { action, application_id, settled } = act;
  const isForm = action === "submit";
  const open = application_id === null ? undefined : () => (isForm ? opens.application(application_id) : opens.referrals());
  return (
    <tr className="border-t border-line">
      <th scope="row" className={cell}>
        <What words={t(`activity.action.${action}`)} about={wentTo(act, site)} hint={t(isForm ? "activity.opens_application" : "activity.opens_referrals")} open={open} />
      </th>
      <td className={`${cell} text-12.5 text-ink2`}>{startedBy(shell, act.started_by)}</td>
      <td className={`${cell} text-12.5`}>{soon(settings.language, act.sent_at)}</td>
      <td className={cell}>
        <Pill tone={tones[settled]} words={t(`activity.settled.${settled}`)} why={settled === "not_confirmed" ? t("activity.never_twice") : ""} />
      </td>
      <td dir="auto" className={`${cell} text-12.5 leading-1.45 text-ink2`}>{proof(shell, act, site)}</td>
    </tr>
  );
}

/** Everything that went out under the candidate's name, who started it, how it settled and what proves it. */
export function Sends({ shell, store, opens }: Props) {
  const { t } = shell;
  const filters = ({ action, settled }: SendsFilter) => (
    <>
      <Pick words={t("activity.head.action")} value={action ?? ""} pick={(picked) => store.look({ action: actions.find((one) => one === picked) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {actions.map((one) => (
          <option key={one} value={one}>
            {t(`activity.action.${one}`)}
          </option>
        ))}
      </Pick>
      <Pick words={t("activity.head.settled")} value={settled ?? ""} pick={(picked) => store.look({ settled: ends.find((one) => one === picked) ?? null })}>
        <option value="">{t("discover.any")}</option>
        {ends.map((one) => (
          <option key={one} value={one}>
            {t(`activity.settled.${one}`)}
          </option>
        ))}
      </Pick>
    </>
  );
  const heads = (
    <>
      <th scope="col" className={`${head} w-[28%]`}>{t("activity.head.action")}</th>
      <th scope="col" className={`${head} w-[13%]`}>{t("activity.head.who")}</th>
      <th scope="col" className={`${head} w-[14%]`}>{t("activity.head.when")}</th>
      <th scope="col" className={`${head} w-[15%]`}>{t("activity.head.settled")}</th>
      <th scope="col" className={`${head} w-[30%]`}>{t("activity.head.proof")}</th>
    </>
  );
  return (
    <List shell={shell} store={store} unread={t("activity.unread")} empty={{ words: t("activity.empty"), action: t("activity.open_applications"), press: opens.applications }} filters={filters}>
      {({ sends, site }) => (
        <Table name={t("activity.sends")} heads={heads}>
          {sends.map((act) => (
            <Line key={act.id} shell={shell} act={act} site={site} opens={opens} />
          ))}
        </Table>
      )}
    </List>
  );
}
