import { type ReactNode, useId, useState, useSyncExternalStore } from "react";
import type { KindUsage, ModelUsage, UsageSummary, Used, Work } from "../api/types";
import { Casey } from "../Casey";
import { count, moment } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import { Segments } from "../Segments";
import { Card } from "../settings/Card";
import { foot } from "../settings/controls";
import { NotSaved } from "../settings/NotSaved";
import type { Ready } from "../shell";
import { amountOf, amountWords, mostLimit } from "./amount";
import { Chart } from "./Chart";
import { joined, spentWords } from "./holds";
import type { UsageStore } from "./store";

const spans = ["month", "day"] as const;
const exampleLimit = 25;
const heading = "text-15 font-extrabold";
const cell = "border-t border-line px-[15px] py-2.5 text-end align-top text-12 whitespace-nowrap first:text-start first:whitespace-normal";

type Props = { shell: Ready; store: UsageStore };
type ShownProps = { shell: Ready; summary: UsageSummary };

function Tile({ name, figure, line }: { name: string; figure: string; line: string }) {
  return (
    <div role="group" aria-label={name} className="rounded-2xl bg-panel px-[15px] py-3 shadow-cardSh">
      <p className="text-11 font-bold tracking-figure text-mute uppercase">{name}</p>
      <p className="mt-0.5 text-24 font-extrabold tracking-title">{figure}</p>
      <p className="text-11.5 leading-1.4 text-ink3">{line}</p>
    </div>
  );
}

function Tiles({ shell: { t, settings }, summary: { total, runs, last_7_days_usd } }: ShownProps) {
  const { language } = settings;
  const number = (value: number): string => count(language, value);
  const sorts = (["paid", "plan", "local", "unpriced"] as const).map((sort) => (total[sort] === 0 ? "" : t(`usage.${sort}`, { number: number(total[sort]) })));
  return (
    <div className="grid shrink-0 grid-cols-3 gap-3">
      <Tile name={t("usage.spend")} figure={dollars(language, total.spend_usd)} line={t("usage.last_7", { spend: dollars(language, last_7_days_usd) })} />
      <Tile name={t("usage.calls")} figure={number(total.calls)} line={joined(...sorts)} />
      <Tile name={t("usage.runs")} figure={number(runs)} line={t("usage.runs_line")} />
    </div>
  );
}

function workName({ t }: Ready, kind: Work): string {
  return kind === "scan" || kind === "llm_test" ? t(`usage.${kind}`) : t(`models.work.${kind}`);
}

/** Dollars, or why there are none. An amount nobody knows never shows as $0.00. */
function Spend({ shell: { t, settings }, used: { calls, unpriced, plan, spend_usd } }: { shell: Ready; used: Used }) {
  if (calls > 0 && calls === unpriced) return <span className="text-warnInk">{t("usage.source.unknown")}</span>;
  if (calls > 0 && calls === plan) return <span className="text-accText">{t("usage.source.plan")}</span>;
  return dollars(settings.language, spend_usd);
}

type TableProps = { title: string; heads: readonly string[]; children: ReactNode; total: ReactNode };

function Table({ title, heads, children, total }: TableProps) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="flex shrink-0 flex-col gap-2">
      <h2 id={id} className={heading}>
        {title}
      </h2>
      <Card>
        <table aria-labelledby={id} className="w-full border-collapse">
          <thead>
            <tr>
              {heads.map((head) => (
                <th key={head} scope="col" className="px-[15px] py-2.5 text-end text-11 font-bold tracking-label text-ink3 uppercase first:text-start">
                  {head}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>{children}</tbody>
          <tfoot className="font-bold">{total}</tfoot>
        </table>
      </Card>
    </section>
  );
}

function Name({ children, line, isTotal = false }: { children: ReactNode; line?: string; isTotal?: boolean }) {
  return (
    <th scope="row" className={cell}>
      <span className={isTotal ? "text-11 font-bold tracking-label uppercase" : "text-12.5 font-semibold"}>{children}</span>
      {line !== undefined && line !== "" && <span className="block text-11 font-medium wrap-anywhere text-mute">{line}</span>}
    </th>
  );
}

function Numbers({ shell, used }: { shell: Ready; used: Used }) {
  const { language } = shell.settings;
  return (
    <>
      <td className={cell}>{count(language, used.calls)}</td>
      <td className={cell}>{count(language, used.tokens_in)}</td>
      <td className={cell}>{count(language, used.tokens_out)}</td>
      <td className={`${cell} font-bold`}>
        <Spend shell={shell} used={used} />
      </td>
    </>
  );
}

function unpriced({ t, settings }: Ready, used: Used): string {
  return used.unpriced === 0 ? "" : t("usage.unpriced", { number: count(settings.language, used.unpriced) });
}

function ByWork({ shell, summary: { kinds, runs, total } }: ShownProps) {
  const { t, settings } = shell;
  const heads = ["work_head", "runs", "calls_head", "tokens_in", "tokens_out", "spend"] as const;
  const row = ({ kind, runs: ran, models, used }: KindUsage) => (
    <tr key={kind}>
      <Name line={[used.calls === 0 ? t("usage.no_call") : models.join(", "), unpriced(shell, used)].filter((part) => part !== "").join(" · ")}>{workName(shell, kind)}</Name>
      <td className={cell}>{count(settings.language, ran)}</td>
      <Numbers shell={shell} used={used} />
    </tr>
  );
  const all = (
    <tr>
      <Name isTotal>{t("usage.all_work")}</Name>
      <td className={cell}>{count(settings.language, runs)}</td>
      <Numbers shell={shell} used={total} />
    </tr>
  );
  return (
    <Table title={t("usage.by_work")} heads={heads.map((head) => t(`usage.${head}`))} total={all}>
      {kinds.map(row)}
    </Table>
  );
}

function ByModel({ shell, summary: { models, total } }: ShownProps) {
  const { t } = shell;
  if (models.length === 0) return null;
  const heads = ["model_head", "calls_head", "tokens_in", "tokens_out", "spend", "from"] as const;
  const row = ({ provider, model, cost_sources, used }: ModelUsage) => (
    <tr key={`${provider} ${model}`}>
      <Name line={t(`models.name.${provider}`)}>
        <span dir="ltr" className="wrap-anywhere">
          {model}
        </span>
      </Name>
      <Numbers shell={shell} used={used} />
      <td className={`${cell} whitespace-normal text-ink3`}>{cost_sources.map((source) => t(`usage.source.${source}`)).join(", ")}</td>
    </tr>
  );
  const all = (
    <tr>
      <Name isTotal line={unpriced(shell, total)}>{t("usage.all_models")}</Name>
      <Numbers shell={shell} used={total} />
      <td className={cell} />
    </tr>
  );
  return (
    <Table title={t("usage.by_model")} heads={heads.map((head) => t(`usage.${head}`))} total={all}>
      {models.map(row)}
    </Table>
  );
}

function Limit({ shell, store, summary, span }: Props & ShownProps & { span: (typeof spans)[number] }) {
  const { t, settings, picked, save } = shell;
  const id = useId();
  const [isWrong, setIsWrong] = useState(false);
  const { language } = settings;
  const setting = `spend_limit_${span}_usd` as const;
  const limit = picked[setting];
  const shown = limit === null ? "" : amountWords(language, limit);
  const { resets_at, unpriced: uncounted } = summary[span];

  async function keep(text: string): Promise<void> {
    const amount = amountOf(language, text);
    setIsWrong(amount === undefined);
    if (amount === undefined || amount === limit) return;
    await save({ [setting]: amount });
    store.refresh();
  }

  return (
    <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-line px-[15px] py-3 first:border-t-0">
      <div className="min-w-0 flex-[1_1_260px]">
        <label htmlFor={`${id}-field`} className="text-13 font-semibold">
          {t(`usage.limit.${span}`)}
        </label>
        <p id={id} role={isWrong ? "alert" : undefined} className={`text-11.5 leading-1.45 ${isWrong ? "text-bad" : "text-mute"}`}>
          {isWrong
            ? t("usage.wrong", { most: count(language, mostLimit), example: amountWords(language, exampleLimit) })
            : joined(
                spentWords(shell, summary, span),
                limit === null ? "" : t("holds.resets", { when: moment(language, resets_at) }),
                uncounted === 0 ? "" : t("usage.uncounted", { number: count(language, uncounted) }),
              )}
        </p>
      </div>
      <input
        key={shown}
        id={`${id}-field`}
        type="text"
        inputMode="decimal"
        autoComplete="off"
        dir="ltr"
        placeholder={t("usage.no_limit")}
        aria-invalid={isWrong}
        aria-describedby={id}
        defaultValue={shown}
        onBlur={({ target }) => void keep(target.value)}
        onKeyDown={({ key, currentTarget }) => {
          if (key === "Enter") currentTarget.blur();
        }}
        className="h-[34px] w-[130px] rounded-[9px] bg-fill px-3 text-end text-13 font-bold text-ink placeholder:font-normal placeholder:text-ink3"
      />
    </div>
  );
}

function Limits({ shell, store, summary }: Props & ShownProps) {
  const { t } = shell;
  return (
    <section aria-labelledby="limits" className="flex shrink-0 flex-col gap-2">
      <h2 id="limits" className={heading}>
        {t("usage.limits")}
      </h2>
      <Card>
        {spans.map((span) => (
          <Limit key={span} shell={shell} store={store} summary={summary} span={span} />
        ))}
      </Card>
      <p className={foot}>{`${t("usage.limits_line")} ${t("usage.empty_limit")}`}</p>
    </section>
  );
}

function Empty({ shell: { t }, open }: { shell: Ready; open: () => void }) {
  return (
    <div className="flex shrink-0 flex-col items-center gap-3 py-10 text-center">
      <Casey width={104} />
      <p className="text-17 font-extrabold">{t("usage.empty")}</p>
      <button type="button" onClick={open} className="min-h-10 rounded-[10px] bg-acc px-5 text-13.5 font-bold text-white">
        {t("usage.discover")}
      </button>
    </div>
  );
}

function Skeleton() {
  return (
    <>
      <div className="grid shrink-0 grid-cols-3 gap-3">
        {Array.from({ length: 3 }, (_, at) => (
          <div key={at} className="h-[92px] rounded-2xl bg-fill" />
        ))}
      </div>
      <div className="h-[220px] shrink-0 rounded-2xl bg-fill" />
      <div className="h-[180px] shrink-0 rounded-2xl bg-fill" />
    </>
  );
}

/** What the app's work used and cost, and the limits the user sets on it. */
export function Usage({ shell, store, open }: Props & { open: () => void }) {
  const { t } = shell;
  const { by, usage } = useSyncExternalStore(store.subscribe, store.read);
  const isEmpty = usage.phase === "shown" && usage.summary.runs === 0 && usage.summary.total.calls === 0;
  return (
    <main aria-busy={usage.phase === "loading"} className="flex min-h-0 min-w-0 flex-col">
      <div className="flex max-w-[1010px] flex-wrap items-center justify-between gap-3 px-7 pt-[18px]">
        <h1 className="text-26 font-extrabold tracking-title">{t("nav.usage")}</h1>
        <Segments
          name="by"
          label={t("usage.group")}
          value={by}
          segments={[
            { value: "day", words: t("usage.by.day") },
            { value: "week", words: t("usage.by.week") },
            { value: "month", words: t("usage.by.month") },
          ]}
          pick={store.group}
        />
      </div>
      <div className="flex min-h-0 max-w-[1010px] flex-1 scroll-pane flex-col gap-5 ps-7 pe-[18px] pt-4 pb-casey">
        <NotSaved shell={shell} />
        {usage.phase === "loading" && <Skeleton />}
        {usage.phase === "unread" && <Failure t={t} title={t("usage.unread")} error={usage.error} again={t("failed.retry")} retry={store.open} />}
        {usage.phase === "shown" && isEmpty && <Empty shell={shell} open={open} />}
        {usage.phase === "shown" && !isEmpty && (
          <>
            <Tiles shell={shell} summary={usage.summary} />
            <section aria-labelledby="chart" className="flex shrink-0 flex-col gap-2">
              <h2 id="chart" className={heading}>
                {t(`usage.chart.${usage.by}`)}
              </h2>
              <Card>
                <Chart shell={shell} by={usage.by} columns={usage.summary.columns} />
              </Card>
            </section>
            <ByWork shell={shell} summary={usage.summary} />
            <ByModel shell={shell} summary={usage.summary} />
          </>
        )}
        {usage.phase === "shown" && <Limits shell={shell} store={store} summary={usage.summary} />}
      </div>
    </main>
  );
}
