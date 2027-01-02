import { useState, useSyncExternalStore } from "react";
import type { MissingBoards, SearchedBoard } from "../api/types";
import { countryName } from "../countries";
import { TitledDialog } from "../Dialog";
import type { DiscoverStore } from "../discover/store";
import { boardName, count, moment, unreadBoards } from "../discover/words";
import { Failure } from "../Failure";
import { Card, Group, Row } from "../settings/Card";
import { quiet } from "../settings/controls";
import type { Ready } from "../shell";
import { Switch } from "../Switch";

type Props = { shell: Ready; discover: DiscoverStore };

/** How many of a job board's jobs are in the user's list, after what the last scan read from it when it is on. */
function jobsOf({ t, settings: { language } }: Ready, { is_enabled, in_list, last_read }: SearchedBoard): string {
  const kept = count(language, in_list);
  if (!is_enabled) return in_list === 0 ? t("wanted.boards.off") : t("wanted.boards.kept", { count: in_list, number: kept });
  if (last_read === null) return t("discover.follow.unread");
  return t("wanted.boards.read", { count: last_read.jobs, number: count(language, last_read.jobs), kept });
}

function Board({ shell, board, turn }: Pick<Props, "shell"> & { board: SearchedBoard; turn: (on: boolean) => void }) {
  const { t, settings } = shell;
  const { source, countries, is_enabled, last_read } = board;
  const names = countries.map((code) => countryName(settings.language, code));
  const failure = is_enabled ? (last_read?.failure ?? null) : null;
  const waiting = is_enabled ? (last_read?.unread ?? 0) : 0;
  return (
    <li className="border-t border-line">
      <label className="flex items-start gap-3 py-2.5">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline gap-x-2">
            <p className="text-14 font-semibold">{boardName(source)}</p>
            <p className="text-12.5 text-ink3">{names.length === 0 ? t("wanted.boards.everywhere") : new Intl.ListFormat(settings.language).format(names)}</p>
          </div>
          <p className="text-12.5 text-ink3">{jobsOf(shell, board)}</p>
          {waiting > 0 && <p className="text-12.5 text-ink3">{t("wanted.boards.unread", { number: count(settings.language, waiting) })}</p>}
          {failure !== null && <p className="text-12.5 text-bad">{t(`error.${failure}`)}</p>}
        </div>
        <span className="mt-2.5 flex">
          <Switch on={is_enabled} turn={turn} />
        </span>
      </label>
    </li>
  );
}

type DialogProps = Props & { boards: readonly SearchedBoard[]; tally: string; scannedAt: number | null; others: string; missing: readonly MissingBoards[]; close: () => void };

function BoardsDialog({ shell, discover, boards, tally, scannedAt, others, missing, close }: DialogProps) {
  const { t, settings } = shell;
  const unread = unreadBoards(settings.language, missing);
  const [failed, setFailed] = useState<{ source: string; error: unknown }>();

  async function turn(source: string, isEnabled: boolean): Promise<void> {
    setFailed(undefined);
    try {
      await discover.turnBoard(source, isEnabled);
    } catch (error: unknown) {
      reportError(error);
      setFailed({ source, error });
    }
  }

  return (
    <TitledDialog name={t("wanted.boards.dialog")} line={t("wanted.boards.from")} icon="globe" wide closes={t("discover.follow.close")} close={close}>
      {failed && <Failure t={t} title={t("wanted.boards.failed", { board: boardName(failed.source) })} error={failed.error} />}
      <section aria-labelledby="job-boards" className="flex min-h-0 flex-col">
        <div className="flex items-baseline gap-3 pb-[7px]">
          <h3 id="job-boards" className="text-11 font-bold tracking-group text-mute uppercase">
            {t("wanted.boards.title")}
          </h3>
          <p aria-live="polite" className="text-12.5 font-semibold text-ink2">
            {tally}
          </p>
          {scannedAt !== null && <p className="ms-auto text-12.5 text-ink3">{t("wanted.boards.last_scan", { when: moment(settings.language, scannedAt) })}</p>}
        </div>
        <ul aria-labelledby="job-boards" className="more-below scroll-pane -mx-2.5 grid min-h-0 grid-cols-2 gap-x-8 ps-2.5">
          {boards.map((board) => (
            <Board key={board.source} shell={shell} board={board} turn={(on) => void turn(board.source, on)} />
          ))}
        </ul>
      </section>
      <dl className="grid shrink-0 grid-cols-[auto_1fr] gap-x-6 gap-y-2 rounded-xl bg-fill px-3.5 py-[11px] text-13">
        <dt className="font-semibold">{t("wanted.boards.also")}</dt>
        <dd className="text-ink2">{others}</dd>
        {unread.length > 0 && (
          <>
            <dt className="font-semibold">{t("discover.missing_title")}</dt>
            <dd className="text-ink2">
              <ul className="flex flex-col gap-[3px]">
                {unread.map(({ country, boards: names }) => (
                  <li key={country}>
                    {t("discover.missing_country", { country })} {names}
                  </li>
                ))}
              </ul>
            </dd>
          </>
        )}
      </dl>
    </TitledDialog>
  );
}

/** How many sources a scan reads, and the window that turns each job board on or off. */
export function JobBoards({ shell, discover }: Props) {
  const { t, settings } = shell;
  const { jobs, turns } = useSyncExternalStore(discover.subscribe, discover.read);
  const [isOpen, setIsOpen] = useState(false);
  if (jobs.phase !== "shown") return null;
  const turned = new Map(turns);
  const boards = jobs.job_boards.map((board) => ({ ...board, is_enabled: turned.get(board.source) ?? board.is_enabled }));
  const on = boards.filter((board) => board.is_enabled).length;
  const feeds = jobs.sources.filter(({ source }) => source === "rss").length;
  const number = (value: number): string => count(settings.language, value);
  const others = jobs.company_systems + feeds;
  const systems = t("wanted.boards.systems", { number: number(jobs.company_systems) });
  const followed = feeds > 0 ? [t("wanted.boards.feeds", { number: number(feeds) })] : [];
  const joined = (kinds: string[]): string => kinds.join(" · ");
  const kinds = joined([systems, t("wanted.boards.boards", { number: number(on) }), ...followed]);
  return (
    <Group id="where-it-looks" title={t("wanted.boards.where")}>
      <Card>
        <Row title={t("wanted.boards.sources")} line={t("wanted.boards.on", { on: number(others + on), all: number(others + boards.length), kinds })} icon="globe">
          <button type="button" onClick={() => setIsOpen(true)} className={quiet}>
            {t("wanted.boards.change", { number: number(others + on) })}
          </button>
        </Row>
      </Card>
      {isOpen && (
        <BoardsDialog
          shell={shell}
          discover={discover}
          boards={boards}
          tally={t("wanted.boards.tally", { on: number(on), all: number(boards.length) })}
          scannedAt={jobs.scans.good?.finished_at ?? null}
          others={joined([systems, ...followed])}
          missing={jobs.missing}
          close={() => setIsOpen(false)}
        />
      )}
    </Group>
  );
}
