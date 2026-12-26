import type { Input } from "../api/client";
import type { Hold, LimitUse, Provider, Settings, UsageSummary, Used } from "../api/types";

export const nothingUsed: Used = { calls: 0, paid: 0, plan: 0, local: 0, unpriced: 0, tokens_in: 0, tokens_out: 0, spend_usd: 0 };
export const midnight = new Date(2026, 11, 26).getTime();

type Shown = Omit<UsageSummary, "month" | "day"> & { month: Omit<LimitUse, "limit_usd">; day: Omit<LimitUse, "limit_usd"> };

/** The core's ledger and holds as the app sees them. The limits come from the settings, as in the core. */
export function fakeUsage() {
  let holds: Hold[] = [];
  let usedUp: Provider[] = [];
  let shown: Shown = {
    total: nothingUsed,
    last_7_days_usd: 0,
    runs: 0,
    columns: [{ starts_on: "2026-12-01", spend_usd: 0 }],
    kinds: [],
    models: [],
    month: { spend_usd: 0, unpriced: 0, resets_at: new Date(2027, 0, 1).getTime() },
    day: { spend_usd: 0, unpriced: 0, resets_at: midnight },
  };

  return {
    hold(...open: Hold[]): void {
      holds = open;
    },
    /** The plans that are used up, whose calls cost extra from now on if the settings allow it. */
    useUp(...plans: Provider[]): void {
      usedUp = plans;
    },
    show(change: Partial<Shown>): void {
      shown = { ...shown, ...change };
    },
    run(name: string, input: unknown, settings: Settings): unknown {
      switch (name) {
        case "usage.summary":
          return {
            ...shown,
            month: { ...shown.month, limit_usd: settings.spend_limit_month_usd },
            day: { ...shown.day, limit_usd: settings.spend_limit_day_usd },
          };
        case "llm.holds.list":
          return { holds, paid_extra: settings.extra_usage_allowed ? usedUp : [] };
        case "llm.holds.retry": {
          const { provider } = input as Input<"llm.holds.retry">;
          holds = holds.filter((hold) => hold.provider !== provider);
          return { holds, paid_extra: [] };
        }
        default:
          return undefined;
      }
    },
  };
}
