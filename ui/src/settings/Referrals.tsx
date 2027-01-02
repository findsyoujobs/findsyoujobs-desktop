import { useId, useState, useSyncExternalStore } from "react";
import type { BackOff, MeterUse, PeopleAccount, PeopleMembership, PeopleMeter } from "../api/types";
import { count, daysWords, moment } from "../discover/words";
import { Failure } from "../Failure";
import type { ReferralsStore } from "../referrals/store";
import { isHeld, isOver, pauseOfAll } from "../referrals/words";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { Card, Group, Row } from "./Card";
import { field, foot, quiet, rowLine, rowName, strong } from "./controls";

const people = [1, 2, 3, 4] as const;
const waits = [1, 2, 3, 0] as const;
const shares = [100, 75, 50, 25] as const;
const mostByHand = 1_000;
const memberships: readonly PeopleMembership[] = ["free", "premium", "sales_navigator", "recruiter_lite"];
const backOffs: readonly BackOff[] = ["safest", "moderate", "most_aggressive"];

type Props = { shell: Ready; store: ReferralsStore; account: PeopleAccount };

/** The account on the site, how it stands, and the ways to sign in, to check it and to forget it. */
export function Account({ shell, store, account }: Props) {
  const { t, settings } = shell;
  const { site, state, name, checked_at, is_reading, settings: chosen } = account;
  if (state === "off") {
    return (
      <Row title={t("referrals.off.title", { site })} icon="people" line={t("referrals.settings.off")}>
        <button type="button" onClick={store.connect} className={strong}>
          {t("referrals.connect", { site })}
        </button>
      </Row>
    );
  }
  const line = [`${t(`referrals.membership.${chosen.membership}`)}.`, checked_at === null ? "" : t("mailbox.last_read", { time: moment(settings.language, checked_at) })].filter((part) => part !== "").join(" ");
  const held = isHeld(account);
  const pause = pauseOfAll(account);
  const canCheck = !is_reading && (pause === undefined || isOver(pause));
  return (
    <Row title={t("referrals.settings.connected", { name })} icon="people" accent line={line}>
      <p role="status" className={`rounded-full px-[9px] py-[3px] text-11.5 font-bold ${held ? "bg-warnSoft text-warnInk" : "bg-goodSoft text-goodInk"}`}>
        {t(is_reading ? "mailbox.state.checking" : held ? "referrals.standing.paused" : "mailbox.state.working")}
      </p>
      {state === "connected" ? (
        <button type="button" disabled={!canCheck} onClick={store.check} className={quiet}>
          {t("mailbox.check_now")}
        </button>
      ) : (
        <button type="button" onClick={store.connect} className={strong}>
          {t("referrals.sign_in", { site })}
        </button>
      )}
      <button type="button" title={t("referrals.settings.disconnect_tip", { site })} onClick={store.disconnect} className={quiet}>
        {t("referrals.settings.disconnect")}
      </button>
    </Row>
  );
}

function Limit({ shell: { t, settings }, store, site, meter, use: { span, most, usual, own } }: Pick<Props, "shell" | "store"> & { site: string | null; meter: PeopleMeter; use: MeterUse["windows"][number] }) {
  const [isWrong, setIsWrong] = useState(false);
  const id = useId();
  const shown = own === null ? "" : String(own);
  const number = (of: number): string => count(settings.language, of);
  const says = [
    own === null ? t("referrals.settings.estimate", { number: number(usual) }) : t("referrals.settings.own"),
    ...(most < usual ? [t("referrals.settings.lowered", { site, number: number(most) })] : []),
  ];

  function keep({ validity, value, valueAsNumber }: HTMLInputElement): void {
    setIsWrong(!validity.valid);
    if (validity.valid && value !== shown) store.set({ limit: { meter, span, most: value === "" ? null : valueAsNumber } });
  }

  return (
    <div className="flex items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      <div className="min-w-0 flex-1">
        <label htmlFor={`${id}-field`} className={rowName}>
          {t(`referrals.settings.limit_in.${span}`, { what: t(`referrals.meter.${meter}`) })}
        </label>
        <p id={id} role={isWrong ? "alert" : undefined} className={`mt-0.5 ${isWrong ? "text-12.5 text-bad" : rowLine}`}>
          {isWrong ? t("referrals.settings.limit_wrong", { most: number(mostByHand) }) : says.join(" ")}
        </p>
      </div>
      <input
        key={shown}
        id={`${id}-field`}
        type="number"
        min={1}
        max={mostByHand}
        step={1}
        aria-invalid={isWrong}
        aria-describedby={id}
        defaultValue={shown}
        onBlur={({ target }) => keep(target)}
        onKeyDown={({ key, currentTarget }) => {
          if (key === "Enter") currentTarget.blur();
        }}
        className={`${field} max-w-[92px]`}
      />
    </div>
  );
}

function Choices({ shell, store, account }: Props) {
  const { t, settings } = shell;
  const { language } = settings;
  const chosen = account.settings;
  const { set } = store;
  const notes = account.meters.find(({ meter }) => meter === "notes")?.windows.find(({ span }) => span === "month");
  const { site } = account;
  return (
    <>
      <Group id="asks" title={t("referrals.settings.asks")}>
        <Card>
          <label className="flex items-center gap-[11px] px-[15px] py-3">
            <span className="min-w-0 flex-1 text-14.5 font-semibold">{t("referrals.settings.first")}</span>
            <Switch on={chosen.asks_first} turn={(asks_first) => set({ asks_first })} />
          </label>
          <Row title={t("referrals.settings.invite")} titleId="invite_says" tip={t("referrals.settings.invite_line")}>
            <Select labelledBy="invite_says" value={chosen.note_asks ? "note" : "bare"} pick={(value) => set({ note_asks: value === "note" })}>
              <option value="note">{t("referrals.settings.note")}</option>
              <option value="bare">{t("referrals.settings.bare")}</option>
            </Select>
          </Row>
          <Row title={t("referrals.settings.people")} titleId="people_per_job" tip={t("referrals.settings.people_line")}>
            <Select labelledBy="people_per_job" value={String(chosen.people_per_job)} pick={(value) => set({ people_per_job: Number(value) })}>
              {people.map((number) => (
                <option key={number} value={number}>
                  {count(language, number)}
                </option>
              ))}
            </Select>
          </Row>
          <Row title={t("referrals.settings.wait")} titleId="wait_days" line={t("referrals.settings.wait_line")}>
            <Select labelledBy="wait_days" value={String(chosen.wait_days)} pick={(value) => set({ wait_days: Number(value) })}>
              {waits.map((number) => (
                <option key={number} value={number}>
                  {number === 0 ? t("referrals.settings.no_wait") : daysWords(language, number)}
                </option>
              ))}
            </Select>
          </Row>
          <Row title={t("referrals.settings.membership", { site })} titleId="membership" line={t("referrals.settings.membership_line")}>
            <Select labelledBy="membership" value={chosen.membership} pick={(value) => set({ membership: memberships.find((one) => one === value) ?? chosen.membership })}>
              {memberships.map((membership) => (
                <option key={membership} value={membership}>
                  {t(`referrals.membership.${membership}`)}
                </option>
              ))}
            </Select>
          </Row>
          {notes && (
            <Row title={t("referrals.settings.notes")} icon="mail" line={t("referrals.settings.notes_line", { site, number: count(language, notes.most) })}>
              <p className="flex shrink-0 items-center gap-1.5 rounded-full bg-fill px-[9px] py-[3px] text-11.5 font-bold text-ink2 before:size-1.5 before:rounded-full before:bg-mute">{t("referrals.settings.used", { used: count(language, notes.used), most: count(language, notes.most) })}</p>
            </Row>
          )}
        </Card>
      </Group>
      <Group id="risk" title={t("referrals.settings.risk")}>
        <Card>
          <Row title={t("referrals.settings.back_off")} titleId="back_off" icon="shield" accent line={t(`referrals.settings.back_off_line.${chosen.back_off}`)}>
            <Select labelledBy="back_off" value={chosen.back_off} pick={(value) => set({ back_off: backOffs.find((one) => one === value) ?? chosen.back_off })}>
              {backOffs.map((one) => (
                <option key={one} value={one}>
                  {t(`referrals.settings.back_offs.${one}`)}
                </option>
              ))}
            </Select>
          </Row>
          <Row title={t("referrals.settings.share")} titleId="share" icon="activity" line={t("referrals.settings.share_line", { site })}>
            <Select labelledBy="share" value={String(chosen.risk_pct)} pick={(value) => set({ risk_pct: Number(value) })}>
              {shares.map((share) => (
                <option key={share} value={share}>
                  {new Intl.NumberFormat(language, { style: "percent" }).format(share / 100)}
                </option>
              ))}
            </Select>
          </Row>
        </Card>
        <p className={foot}>{t("referrals.off.risk_line", { site })}</p>
      </Group>
      <Group id="limits" title={t("referrals.settings.limits")}>
        <Card>
          {account.meters.flatMap(({ meter, windows }) => windows.map((use) => <Limit key={`${meter} ${use.span}`} shell={shell} store={store} site={site} meter={meter} use={use} />))}
        </Card>
        <p className={foot}>{t("referrals.settings.limits_line", { site })}</p>
      </Group>
    </>
  );
}

/** The account the app asks from, what it asks, and how near the site's limits it goes. */
export function Referrals({ shell, store }: Pick<Props, "shell" | "store">) {
  const { t } = shell;
  const { people: listed, failed } = useSyncExternalStore(store.subscribe, store.read);
  if (listed.phase === "loading") return null;
  if (listed.phase === "unopened") return <Failure t={t} title={t("referrals.unopened")} error={listed.error} again={t("failed.retry")} retry={store.refresh} />;
  const { account } = listed.list;
  if (account.site === null) return <p className="text-13.5 text-ink2">{t("referrals.settings.none")}</p>;
  return (
    <>
      {failed && <Failure t={t} title={t(`referrals.failed.${failed.act}`)} error={failed.error} />}
      <Group id="account" title={t("referrals.settings.account", { site: account.site })}>
        <Card>
          <Account shell={shell} store={store} account={account} />
        </Card>
      </Group>
      <Choices shell={shell} store={store} account={account} />
    </>
  );
}
