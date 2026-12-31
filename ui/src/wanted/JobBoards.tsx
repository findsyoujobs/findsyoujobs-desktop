import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { MissingBoards, SearchedBoard } from "../api/types";
import { countryName } from "../countries";
import { TitledDialog } from "../Dialog";
import type { DiscoverStore } from "../discover/store";
import { boardName, count, lastRead } from "../discover/words";
import { Failure } from "../Failure";
import { Card, Group, Row } from "../settings/Card";
import { quiet } from "../settings/controls";
import type { Ready } from "../shell";
import { Switch } from "../Switch";

type Props = { shell: Ready; discover: DiscoverStore };

function About({ shell: { t, settings }, source, countries, children }: Pick<Props, "shell"> & Pick<SearchedBoard, "source" | "countries"> & { children?: ReactNode }) {
  const { language } = settings;
  const names = countries.map((code) => countryName(language, code));
  return (
    <div className="min-w-0 flex-1">
      <div className="flex flex-wrap items-baseline gap-x-2">
        <p className="text-14 font-semibold">{boardName(source)}</p>
        <p className="text-12.5 text-ink3">{names.length === 0 ? t("wanted.boards.everywhere") : new Intl.ListFormat(language).format(names)}</p>
      </div>
      {children}
    </div>
  );
}

function Board({ shell, board: { source, countries, is_enabled, last_read }, turn }: Pick<Props, "shell"> & { board: SearchedBoard; turn: (on: boolean) => void }) {
  const { t, settings } = shell;
  const failure = last_read?.failure ?? null;
  return (
    <li>
      <label className="flex items-center gap-3 py-2.5">
        <About shell={shell} source={source} countries={countries}>
          {(is_enabled || last_read !== null) && <p className="text-12.5 text-ink3">{lastRead(t, settings.language, last_read)}</p>}
          {failure !== null && <p className="text-12.5 text-bad">{t(`error.${failure}`)}</p>}
        </About>
        <Switch on={is_enabled} turn={turn} />
      </label>
    </li>
  );
}

function unreadBoards(missing: readonly MissingBoards[]): Pick<SearchedBoard, "source" | "countries">[] {
  const sources = new Set(missing.flatMap(({ boards }) => boards));
  return [...sources].map((source) => ({ source, countries: missing.filter(({ boards }) => boards.includes(source)).map(({ country }) => country) }));
}

type DialogProps = Props & { boards: readonly SearchedBoard[]; missing: readonly MissingBoards[]; others: readonly string[]; close: () => void };

function BoardsDialog({ shell, discover, boards, missing, others, close }: DialogProps) {
  const { t } = shell;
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
        <h3 id="job-boards" className="border-b border-line pb-1.5 text-11 font-bold tracking-group text-mute uppercase">
          {t("wanted.boards.title")}
        </h3>
        <ul aria-labelledby="job-boards" className="more-below scroll-pane -mx-2.5 min-h-0 divide-y divide-line ps-2.5">
          {boards.map((board) => (
            <Board key={board.source} shell={shell} board={board} turn={(on) => void turn(board.source, on)} />
          ))}
          {unreadBoards(missing).map(({ source, countries }) => (
            <li key={source} className="flex items-center gap-3 py-2.5">
              <About shell={shell} source={source} countries={countries} />
              <span className="rounded-full bg-fill px-2.5 py-0.5 text-11.5 font-semibold text-ink2">{t("wanted.boards.unread")}</span>
            </li>
          ))}
        </ul>
      </section>
      <div className="grid shrink-0 grid-cols-3 gap-3">
        {others.map((other) => (
          <p key={other} className="rounded-[11px] bg-fill px-3 py-2.5 text-13">
            {other}
          </p>
        ))}
      </div>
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
  const kinds = [systems, t("wanted.boards.boards", { number: number(on) }), ...followed].join(" · ");
  return (
    <Group id="where-it-looks" title={t("wanted.boards.where")}>
      <Card>
        <Row title={t("wanted.boards.sources")} line={t("wanted.boards.on", { on: number(others + on), all: number(others + boards.length), kinds })} icon="globe">
          <button type="button" onClick={() => setIsOpen(true)} className={quiet}>
            {t("wanted.boards.change", { number: number(others + on) })}
          </button>
        </Row>
      </Card>
      {isOpen && <BoardsDialog shell={shell} discover={discover} boards={boards} missing={jobs.missing} others={[systems, ...followed]} close={() => setIsOpen(false)} />}
    </Group>
  );
}
