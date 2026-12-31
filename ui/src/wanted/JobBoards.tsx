import { useState, useSyncExternalStore } from "react";
import type { SearchedBoard } from "../api/types";
import { countryName } from "../countries";
import { TitledDialog } from "../Dialog";
import type { DiscoverStore } from "../discover/store";
import { boardName, lastRead } from "../discover/words";
import { Failure } from "../Failure";
import { Card, Group, Row } from "../settings/Card";
import { quiet } from "../settings/controls";
import type { Ready } from "../shell";
import { Switch } from "../Switch";

type Props = { shell: Ready; discover: DiscoverStore };

function Board({ shell: { t, settings }, board: { source, countries, is_enabled, last_read }, turn }: Pick<Props, "shell"> & { board: SearchedBoard; turn: (on: boolean) => void }) {
  const { language } = settings;
  const failure = last_read?.failure ?? null;
  return (
    <li>
      <label className="flex items-center gap-3 py-2.5">
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline gap-x-2">
            <p className="text-[14px] font-semibold">{boardName(source)}</p>
            <p className="text-[12px] text-ink3">{new Intl.ListFormat(language).format(countries.map((code) => countryName(language, code)))}</p>
          </div>
          {(is_enabled || last_read !== null) && <p className="text-[12px] text-ink3">{lastRead(t, language, last_read)}</p>}
          {failure !== null && <p className="text-[12px] text-bad">{t(`error.${failure}`)}</p>}
        </div>
        <Switch on={is_enabled} turn={turn} />
      </label>
    </li>
  );
}

function BoardsDialog({ shell, discover, boards, close }: Props & { boards: readonly SearchedBoard[]; close: () => void }) {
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
    <TitledDialog name={t("wanted.boards.dialog")} line={t("wanted.boards.from")} icon="globe" closes={t("discover.follow.close")} close={close}>
      {failed && <Failure t={t} title={t("wanted.boards.failed", { board: boardName(failed.source) })} error={failed.error} />}
      <section aria-labelledby="job-boards" className="flex min-h-0 flex-col gap-1.5">
        <h3 id="job-boards" className="text-[11px] font-bold tracking-[.09em] text-mute uppercase">
          {t("wanted.boards.title")}
        </h3>
        <ul className="min-h-0 divide-y divide-line overflow-y-auto border-t border-line">
          {boards.map((board) => (
            <Board key={board.source} shell={shell} board={board} turn={(on) => void turn(board.source, on)} />
          ))}
        </ul>
      </section>
    </TitledDialog>
  );
}

/** The job boards of many companies that a scan searches, and the window that turns each one on or off. */
export function JobBoards({ shell, discover }: Props) {
  const { t, settings } = shell;
  const { jobs } = useSyncExternalStore(discover.subscribe, discover.read);
  const [isOpen, setIsOpen] = useState(false);
  if (jobs.phase !== "shown" || jobs.job_boards.length === 0) return null;
  const on = jobs.job_boards.filter((board) => board.is_enabled).map((board) => boardName(board.source));
  const names = new Intl.ListFormat(settings.language).format(on);
  const line = on.length === 0 ? t("wanted.boards.off") : t("wanted.boards.on", { on: on.length, all: jobs.job_boards.length, names });
  return (
    <Group id="where-it-looks" title={t("wanted.boards.where")}>
      <Card>
        <Row title={t("wanted.boards.title")} line={line} icon="globe">
          <button type="button" aria-label={`${t("models.change")}, ${t("wanted.boards.title")}`} onClick={() => setIsOpen(true)} className={quiet}>
            {t("models.change")}
          </button>
        </Row>
      </Card>
      {isOpen && <BoardsDialog shell={shell} discover={discover} boards={jobs.job_boards} close={() => setIsOpen(false)} />}
    </Group>
  );
}
