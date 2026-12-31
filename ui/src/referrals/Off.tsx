import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";

const does = ["finds", "invites", "waits"] as const;
const never = ["posts", "messages", "sends"] as const;

function List({ title, icon, ink, lines }: { title: string; icon: "check" | "x"; ink: string; lines: readonly string[] }) {
  return (
    <div className="flex flex-col gap-2 rounded-xl bg-listBg p-3.5 shadow-flat">
      <h3 className="text-13.5 font-bold">{title}</h3>
      <ul className="flex flex-col gap-2">
        {lines.map((line) => (
          <li key={line} className="flex gap-2 text-13 leading-1.45 text-ink2">
            <span className={`pt-px ${ink}`}>
              <Icon name={icon} size={14} />
            </span>
            {line}
          </li>
        ))}
      </ul>
    </div>
  );
}

/** What the app does with the account on the site, what it never does there, and what the candidate risks. `wayOut` says how they end that risk later. */
export function Promises({ t, site, wayOut }: { t: Translate; site: string | null; wayOut?: string }) {
  return (
    <>
      <div className="grid grid-cols-2 gap-3">
        <List title={t("referrals.off.does")} icon="check" ink="text-goodInk" lines={does.map((line) => t(`referrals.off.${line}`))} />
        <List title={t("referrals.off.never")} icon="x" ink="text-ink3" lines={never.map((line) => t(`referrals.off.${line}`, { site }))} />
      </div>
      <div className="flex items-start gap-2.5 rounded-xl bg-warnSoft px-3.5 py-3 text-13 leading-1.5 text-ink2">
        <span className="pt-px text-warnInk">
          <Icon name="shield" size={16} />
        </span>
        <p>
          <b className="text-ink">{t("referrals.off.risk")}</b> {t("referrals.off.risk_line", { site })} {wayOut}
        </p>
      </div>
    </>
  );
}

/** The screen while no account is connected. */
export function Off({ t, site, connect }: { t: Translate; site: string | null; connect: () => void }) {
  return (
    <div className="flex max-w-[720px] flex-col gap-3 rounded-2xl bg-panel p-5 shadow-cardSh">
      <div className="flex items-center gap-[11px]">
        <span className="grid size-[34px] shrink-0 place-items-center rounded-[10px] bg-fill text-ink3">
          <Icon name="people" size={18} />
        </span>
        <h2 className="text-16 font-extrabold">{t("referrals.off.title", { site })}</h2>
      </div>
      <p className="text-13.5 leading-1.55 text-ink2">{t("referrals.off.line")}</p>
      <Promises t={t} site={site} />
      <button type="button" onClick={connect} className="flex min-h-10 items-center gap-2 self-start rounded-[10px] bg-acc px-[18px] text-14 font-bold text-white">
        <Icon name="people" size={16} />
        {t("referrals.connect", { site })}
      </button>
    </div>
  );
}
