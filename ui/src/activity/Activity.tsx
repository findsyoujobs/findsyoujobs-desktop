import { useState, useSyncExternalStore } from "react";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { Runs } from "./Runs";
import { Sends } from "./Sends";
import type { ActivityStore } from "./store";

const tabs = { runs: "activity", sends: "upload" } as const;
type Tab = keyof typeof tabs;

type Opens = { application: (id: string) => void; applications: () => void; referrals: () => void };
type Props = { shell: Ready; store: ActivityStore; opens: Opens; scan: () => void };

/** What the app did, and what of it went out under the candidate's name. */
export function Activity({ shell, store: { runs, sends }, opens, scan }: Props) {
  const { t, settings } = shell;
  const [tab, setTab] = useState<Tab>("runs");
  const lists = { runs: useSyncExternalStore(runs.subscribe, runs.read), sends: useSyncExternalStore(sends.subscribe, sends.read) };
  const all = (of: Tab): string => {
    const { page, isFiltered } = lists[of];
    return page === undefined || isFiltered ? "" : count(settings.language, page.total);
  };
  return (
    <main className="flex min-h-0 min-w-0 flex-col ps-[18px] pt-[18px]">
      <h1 className="text-26 font-extrabold tracking-title">{t("nav.activity")}</h1>
      <div role="group" aria-label={t("activity.look")} className="-ms-[18px] mt-2 flex shrink-0 border-b border-line ps-[13px]">
        {(["runs", "sends"] as const).map((of) => (
          <button
            key={of}
            type="button"
            aria-pressed={tab === of}
            onClick={() => setTab(of)}
            className={`flex shrink-0 items-center gap-1.5 border-b-2 px-[9px] pt-[7px] pb-2 text-13 ${tab === of ? "border-acc font-bold text-accText" : "border-transparent font-medium text-ink3"}`}
          >
            <Icon name={tabs[of]} size={14} />
            {t(`activity.tab.${of}`)} <span className="font-medium text-mute">{all(of)}</span>
          </button>
        ))}
      </div>
      {tab === "runs" ? <Runs shell={shell} store={runs} opens={opens} scan={scan} /> : <Sends shell={shell} store={sends} opens={opens} />}
    </main>
  );
}
