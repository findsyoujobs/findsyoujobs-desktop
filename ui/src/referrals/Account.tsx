import type { MeterUse, PeopleAccount } from "../api/types";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { isOver, pauseOfAll, stamp, stampDay } from "./words";

/** What the strip says of the account: who it is, or why nothing goes out. */
export function accountName(shell: Ready, account: PeopleAccount): string {
  const { t } = shell;
  const { state, name, site } = account;
  const pause = pauseOfAll(account);
  if (state === "signed_out") return t("referrals.account.signed_out", { site });
  if (state === "checkpoint") return t("referrals.account.checkpoint", { site });
  if (state === "to_continue") return t("referrals.account.to_continue", { site });
  if (pause !== undefined) {
    if (pause.until === null) return t("referrals.account.for_good", { site });
    return isOver(pause) ? t("referrals.account.over", { site }) : t("referrals.account.paused", { site, when: stamp(shell, pause.until) });
  }
  return t("referrals.account.named", { name, site });
}

function accountLine(shell: Ready, { settings, state, pauses, read_at }: PeopleAccount): string {
  const { t } = shell;
  const read = read_at === null ? t("referrals.account.never_read") : t(state === "connected" ? "referrals.account.read" : "referrals.account.last_read", { when: stamp(shell, read_at) });
  const says = pauses.map(({ signal, meter }) => t(meter !== null ? `referrals.signal.limit_${meter}` : signal === "restricted" ? "referrals.signal.restricted" : "referrals.signal.throttled"));
  return [t(`referrals.membership.${settings.membership}`), ...(says.length === 0 ? [read] : says)].join(" · ");
}

function Meter({ shell, use }: { shell: Ready; use: MeterUse }) {
  const { t, settings } = shell;
  const { language } = settings;
  const spans = use.windows.flatMap(({ span, used, most }) => (span === "hour" ? [] : [{ span, used, most }]));
  const room = Math.max(0, Math.min(...spans.map(({ used, most }) => most - used)));
  const share = Math.max(...spans.map(({ used, most }) => (most === 0 ? 1 : Math.min(1, used / most))));
  const tone = share >= 1 ? "bg-bad" : share >= 2 / 3 ? "bg-active" : "bg-good";
  const sizes = spans.map(({ span, used, most }) => t(`referrals.span.${span}`, { used: count(language, used), most: count(language, most) }));
  const remaining = use.is_paused ? t("referrals.meter_paused") : room === 0 ? t("referrals.none_remain") : t("referrals.remaining", { number: count(language, room) });
  const next = use.free_at === null ? [] : [t("referrals.next_free", { when: stampDay(shell, use.free_at) })];
  return (
    <div className="flex min-w-[128px] flex-col gap-1">
      <p className="flex items-baseline gap-1.5">
        <span className="text-12 font-bold text-ink2">{t(`referrals.meter.${use.meter}`)}</span>
        <span className={`text-11.5 font-semibold ${use.is_paused || room === 0 ? "text-bad" : "text-ink3"}`}>{remaining}</span>
      </p>
      <span aria-hidden="true" className="block h-1.5 w-28 overflow-hidden rounded-[3px] bg-segTodo">
        <span style={{ width: `${share * 100}%` }} className={`block h-1.5 rounded-[3px] ${tone}`} />
      </span>
      <p className="text-11 text-mute">{[...sizes, ...next].join(" · ")}</p>
    </div>
  );
}

/** Whose account the app asks from, and how much of its limits is used. */
export function AccountStrip({ shell, account, limits }: { shell: Ready; account: PeopleAccount; limits: () => void }) {
  return (
    <section aria-label={accountName(shell, account)} className="me-[18px] mt-3 flex shrink-0 flex-wrap items-center gap-3.5 rounded-[14px] bg-panel px-[13px] py-[11px] shadow-cardSh">
      <div className="flex min-w-0 items-center gap-[9px]">
        <span className="grid size-[30px] shrink-0 place-items-center rounded-[9px] bg-accSoft text-accText">
          <Icon name="people" size={16} />
        </span>
        <div className="min-w-0">
          <p className="text-13 font-bold whitespace-nowrap">{accountName(shell, account)}</p>
          <p className="text-11.5 whitespace-nowrap text-mute">{accountLine(shell, account)}</p>
        </div>
      </div>
      {account.meters.map((use) => (
        <Meter key={use.meter} shell={shell} use={use} />
      ))}
      <button type="button" onClick={limits} className="ms-auto min-h-8 shrink-0 rounded-[9px] bg-fill px-3 text-12.5 font-semibold whitespace-nowrap">
        {shell.t("referrals.limits")}
      </button>
    </section>
  );
}

/** Says that every invite goes with no note until the account has one again. */
export function NoNotes({ shell, account }: { shell: Ready; account: PeopleAccount }) {
  const { t, settings } = shell;
  const notes = account.meters.find(({ meter }) => meter === "notes");
  const month = notes?.windows.find(({ span }) => span === "month");
  if (notes?.free_at === null || notes?.free_at === undefined || month === undefined || month.used < month.most) return null;
  return (
    <div className="me-[18px] mt-2 flex shrink-0 items-start gap-2.5 rounded-xl bg-warnSoft px-[13px] py-2.5 text-13 leading-1.5 text-ink2">
      <span className="pt-px text-warnInk">
        <Icon name="info" size={16} />
      </span>
      <p>
        <b className="text-ink">{t("referrals.no_notes", { when: stamp(shell, notes.free_at) })}</b> {t("referrals.no_notes_line", { number: count(settings.language, month.most) })}
      </p>
    </div>
  );
}
