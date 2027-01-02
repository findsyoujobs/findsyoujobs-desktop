import { useState, useSyncExternalStore } from "react";
import type { PeopleAccount } from "../api/types";
import { count } from "../discover/words";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import type { ReferralsStore } from "./store";
import { isOver, queued, stamp } from "./words";

type Told = { isWarning: boolean; icon: IconName; title: string; line: string; act?: { words: string; go: () => void } };

function told(shell: Ready, store: ReferralsStore, account: PeopleAccount, waiting: number): Told | undefined {
  const { t, settings } = shell;
  const { state, state_since, site, pauses, meters } = account;
  const when = stamp(shell, state_since);
  const line = waiting === 0 ? t("referrals.banner.goes_on") : t("referrals.banner.waits", { count: waiting, number: count(settings.language, waiting) });
  switch (state) {
    case "off":
      return undefined;
    case "signed_out":
      return { isWarning: true, icon: "alert", title: t("referrals.banner.signed_out", { site, when }), line, act: { words: t("referrals.sign_in", { site }), go: store.connect } };
    case "checkpoint":
      return { isWarning: true, icon: "shield", title: t("referrals.banner.checkpoint", { site, when }), line: t("referrals.banner.checkpoint_line"), act: { words: t("referrals.banner.open_check"), go: store.connect } };
    case "to_continue":
      return { isWarning: true, icon: "check", title: t("referrals.banner.to_continue", { site }), line: t("referrals.banner.to_continue_line"), act: { words: t("referrals.banner.continue"), go: store.resume } };
    case "connected":
      break;
  }
  const [first] = pauses;
  if (first === undefined) return undefined;
  const { signal, until } = first;
  const title = t(`referrals.banner.${signal}`, { site, when: stamp(shell, newest(account)) });
  if (until === null) return { isWarning: false, icon: "shield", title, line: t("referrals.banner.for_good", { site }) };
  const day = meters.find((use) => use.meter === "invites")?.windows.find(({ span }) => span === "day");
  const ends = pauses.flatMap((pause) => {
    if (pause.until === null) return [];
    const end = isOver(pause) ? "over" : "until";
    return [t(pause.meter === null ? `referrals.banner.${end}` : `referrals.banner.${end}_${pause.meter}`, { site, when: stamp(shell, pause.until) })];
  });
  const lines = [
    ...ends,
    ...(signal === "restricted" && day ? [t("referrals.banner.then", { number: count(settings.language, day.most) })] : []),
    t("referrals.banner.goes_on"),
  ];
  return { isWarning: signal === "throttled", icon: "shield", title, line: lines.join(" ") };
}

function newest({ pauses }: PeopleAccount): number {
  return Math.max(0, ...pauses.map(({ since }) => since));
}

/** Across the top of every screen: the site stopped the asks, or waits for the candidate. */
export function ReferralsBanner({ shell, store, open }: { shell: Ready; store: ReferralsStore; open: (() => void) | undefined }) {
  const { people } = useSyncExternalStore(store.subscribe, store.read);
  const [hidden, setHidden] = useState({ stop: "", since: 0 });
  if (people.phase !== "listed") return null;
  const { t } = shell;
  const { account } = people.list;
  const stop = `${account.state} ${account.state_since}`;
  const since = newest(account);
  const said = told(shell, store, account, queued(people.list).length);
  if (said === undefined || (hidden.stop === stop && since <= hidden.since) || account.signing_in !== null) return null;
  const { isWarning, icon, title, line, act } = said;
  const hide = t(account.state === "to_continue" ? "referrals.banner.not_now" : "holds.hide");
  return (
    <div role="alert" className={`flex flex-wrap items-center gap-x-3 gap-y-2 border-b border-line px-[18px] py-2.5 ${isWarning ? "bg-warnSoft" : "bg-badSoft"}`}>
      <span className={isWarning ? "text-warnInk" : "text-bad"}>
        <Icon name={icon} size={17} />
      </span>
      <p className="min-w-0 flex-[1_1_320px] text-13.5 leading-1.5">
        <strong className="font-bold">{title}</strong> {line}
      </p>
      {act && (
        <button type="button" onClick={act.go} className="min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white">
          {act.words}
        </button>
      )}
      {open && (
        <button type="button" onClick={open} className="min-h-[34px] shrink-0 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat">
          {t("referrals.banner.details")}
        </button>
      )}
      <button type="button" aria-label={hide} title={hide} onClick={() => setHidden({ stop, since })} className="grid size-[34px] shrink-0 place-items-center rounded-[9px] text-ink2">
        <Icon name="x" size={16} />
      </button>
    </div>
  );
}
