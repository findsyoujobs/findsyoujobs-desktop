import { startOfDay } from "../applications/dates";
import type { Column, UsageBy } from "../api/types";
import { dollars } from "../dollars";
import type { Ready } from "../shell";

const mostNames = 8;

/** The top of the axis: a round amount that no column passes. */
function topOf(highest: number): number {
  if (highest === 0) return 1;
  const power = 10 ** Math.floor(Math.log10(highest));
  return ([1, 1.5, 2, 3, 5].find((step) => step * power >= highest) ?? 10) * power;
}

function dayFormat(language: string, by: UsageBy): Intl.DateTimeFormat {
  return new Intl.DateTimeFormat(language, by === "month" ? { month: "short", year: "numeric" } : { month: "short", day: "numeric" });
}

/** The dollars of each day, week or month. The last column still fills. */
export function Chart({ shell: { t, settings }, by, columns }: { shell: Ready; by: UsageBy; columns: readonly Column[] }) {
  const { language } = settings;
  const spend = (amount: number): string => dollars(language, amount);
  const when = ({ starts_on }: Column): string => dayFormat(language, by).format(startOfDay(starts_on));
  const [first] = columns;
  if (first === undefined) return null;
  const lowest = columns.reduce((low, column) => (column.spend_usd < low.spend_usd ? column : low), first);
  const highest = columns.reduce((high, column) => (column.spend_usd > high.spend_usd ? column : high), first);
  const top = topOf(highest.spend_usd);
  const every = Math.ceil(columns.length / mostNames);
  return (
    <figure
      aria-label={t("usage.range", { low: spend(lowest.spend_usd), low_when: when(lowest), high: spend(highest.spend_usd), high_when: when(highest) })}
      className="flex flex-col gap-2 px-[15px] pt-4 pb-3"
    >
      <div className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-2.5">
        <div aria-hidden="true" className="flex h-[150px] flex-col justify-between text-end text-[11px] leading-none text-mute">
          {[top, top / 2, 0].map((tick) => (
            <span key={tick}>{spend(tick)}</span>
          ))}
        </div>
        <ol className="flex h-[150px] items-stretch gap-0.5 border-b border-line">
          {columns.map((column, at) => {
            const isLast = at === columns.length - 1;
            const height = `${(column.spend_usd / top) * 100}%`;
            return (
              <li key={column.starts_on} className="group relative flex min-w-0 flex-1 items-end justify-center">
                <span style={{ height }} className={`w-full max-w-9 rounded-t-[4px] ${column.spend_usd > 0 ? "min-h-0.5" : ""} ${isLast ? "bg-accSoft" : "bg-acc"}`} />
                <span
                  className={`pointer-events-none absolute bottom-full z-10 mb-1 rounded-lg bg-ink px-2 py-1 text-[11.5px] font-semibold whitespace-nowrap text-panel opacity-0 group-hover:opacity-100 ${
                    at < columns.length / 2 ? "start-0" : "end-0"
                  }`}
                >
                  {`${when(column)}: ${spend(column.spend_usd)}${isLast ? `, ${t("usage.so_far")}` : ""}`}
                </span>
              </li>
            );
          })}
        </ol>
        <span />
        <div aria-hidden="true" className="flex gap-0.5 pt-1.5 text-[11px] text-mute">
          {columns.map((column, at) => (
            <span key={column.starts_on} className="flex min-w-0 flex-1 justify-center whitespace-nowrap">
              {at % every === 0 && <span className="w-0 overflow-visible"><span className="inline-block -translate-x-1/2 rtl:translate-x-1/2">{when(column)}</span></span>}
            </span>
          ))}
        </div>
      </div>
      <figcaption className="text-[12.5px] text-ink3">{t("usage.filling")}</figcaption>
    </figure>
  );
}
