import { type ReactNode, useSyncExternalStore } from "react";
import { Casey } from "../Casey";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Hint } from "../Hint";
import type { Ready } from "../shell";
import { type ListState, type ListStore, pageSize } from "./store";

const turn = "min-h-[34px] rounded-[9px] bg-panel px-3.5 text-13 font-semibold shadow-flat disabled:opacity-50";
const main = "min-h-[38px] rounded-[10px] bg-acc px-4 text-13.5 font-bold text-white";
const looks = {
  good: { pill: "bg-goodSoft text-goodInk", dot: "bg-good" },
  acc: { pill: "bg-accSoft text-accText", dot: "bg-acc" },
  warn: { pill: "bg-warnSoft text-warnInk", dot: "bg-active" },
  bad: { pill: "bg-badSoft text-bad", dot: "bg-bad" },
  mute: { pill: "bg-fill text-ink2", dot: "bg-mute" },
} as const;
export type Tone = keyof typeof looks;

/** How a line ended. Its hint says what that means, where the words alone do not. */
export function Pill({ tone, words, why }: { tone: Tone; words: string; why: string }) {
  const { pill, dot } = looks[tone];
  return (
    <Hint words={why}>
      {(id) => (
        <span aria-describedby={id} tabIndex={why === "" ? undefined : 0} className={`-mt-[3px] inline-flex min-h-[22px] items-center gap-1.5 rounded-full align-top px-[9px] text-11.5 font-bold whitespace-nowrap ${pill}`}>
          <span className={`size-[7px] rounded-full ${dot}`} />
          {words}
        </span>
      )}
    </Hint>
  );
}

/** The first cell of a line: what it was, and what about. A press opens that, if it is still there. */
export function What({ words, about, hint, open, children }: { words: string; about: string; hint: string; open: (() => void) | undefined; children?: ReactNode }) {
  const text = (
    <>
      <span className="block text-13.5 font-semibold">{words}</span>
      {about !== "" && (
        <span className="mt-[3px] block text-start text-11.5 font-medium text-mute">
          <bdi>{about}</bdi>
        </span>
      )}
      {children}
    </>
  );
  if (open === undefined) return text;
  return (
    <Hint words={hint}>
      {(id) => (
        <button type="button" aria-describedby={id} onClick={open} className="w-full text-start">
          {text}
        </button>
      )}
    </Hint>
  );
}

/** A table of lines on a card. */
export function Table({ name, heads, children }: { name: string; heads: ReactNode; children: ReactNode }) {
  return (
    <div className="shrink-0 overflow-x-auto rounded-xl bg-panel shadow-cardSh">
      <table aria-label={name} className="w-full min-w-[720px] table-fixed border-collapse">
        <thead className="bg-fill text-ink3">
          <tr>{heads}</tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}

function Skeleton() {
  return (
    <div className="shrink-0 overflow-hidden rounded-xl bg-panel shadow-cardSh">
      <div className="h-[34px] bg-fill" />
      {Array.from({ length: 6 }, (_, at) => (
        <div key={at} className="flex items-center gap-6 border-t border-line px-3 py-4">
          <span className="h-2.5 w-[180px] rounded-[5px] bg-fill" />
          <span className="h-2.5 w-[60px] rounded-[5px] bg-fill" />
          <span className="h-2.5 w-[80px] rounded-[5px] bg-fill" />
          <span className="ms-auto h-2.5 w-[200px] rounded-[5px] bg-fill" />
        </div>
      ))}
    </div>
  );
}

type Props<Filter, Page> = {
  shell: Ready;
  store: ListStore<Filter, Page>;
  /** What to say when the app could not read the list. */
  unread: string;
  /** What to say of an empty list, and the way on. */
  empty: { words: string; action: string; press: () => void };
  filters: (filter: Filter) => ReactNode;
  children: (page: Page) => ReactNode;
};

/** 1 list of Activity: its filters, its page, and what stands there while it is empty or not read. */
export function List<Filter, Page extends { total: number }>({ shell: { t, settings }, store, unread: failed, empty, filters, children }: Props<Filter, Page>) {
  const { filter, isFiltered, offset, page, unread }: ListState<Filter, Page> = useSyncExternalStore(store.subscribe, store.read);
  const isEmpty = page?.total === 0 && !isFiltered;
  const number = (value: number): string => count(settings.language, value);
  return (
    <section aria-busy={page === undefined && unread === undefined} className="flex min-h-0 flex-1 flex-col">
      {page && !isEmpty && <div className="mt-3.5 flex flex-wrap items-center gap-2.5 pe-[18px]">{filters(filter)}</div>}
      <div className="mt-2 flex min-h-0 flex-1 flex-col scroll-pane gap-3 pe-2 pt-1 pb-casey">
        {unread && <Failure t={t} title={failed} error={unread.error} again={t("failed.retry")} retry={store.refresh} />}
        {page === undefined && unread === undefined && <Skeleton />}
        {isEmpty && (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
            <Casey width={104} />
            <h2 className="text-17 font-extrabold">{empty.words}</h2>
            <button type="button" onClick={empty.press} className={main}>
              {empty.action}
            </button>
          </div>
        )}
        {page?.total === 0 && isFiltered && (
          <div className="flex items-center gap-3">
            <p className="text-13.5 text-ink3">{t("activity.no_match")}</p>
            <button type="button" onClick={store.clear} className={turn}>
              {t("discover.clear")}
            </button>
          </div>
        )}
        {page && page.total > 0 && children(page)}
        {page && page.total > pageSize && (
          <div className="flex shrink-0 items-center gap-2.5 pe-2.5">
            <p role="status" className="flex-1 text-12.5 text-ink3">
              {t("activity.range", { from: number(offset + 1), to: number(Math.min(offset + pageSize, page.total)), total: number(page.total) })}
            </p>
            <button type="button" disabled={offset === 0} onClick={store.newer} className={turn}>
              {t("activity.newer")}
            </button>
            <button type="button" disabled={offset + pageSize >= page.total} onClick={store.older} className={turn}>
              {t("activity.older")}
            </button>
          </div>
        )}
      </div>
    </section>
  );
}
