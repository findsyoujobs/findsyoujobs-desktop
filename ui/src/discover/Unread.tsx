import type { MissingBoards, UnreadBoard } from "../api/types";
import { Avatar } from "../Avatar";
import { TitledDialog } from "../Dialog";
import type { Ready } from "../shell";
import { boardName, companyName, unreadBoards } from "./words";

const heading = "text-13 font-bold";

type Props = { shell: Ready; boards: readonly UnreadBoard[]; missing: readonly MissingBoards[]; close: () => void };

/** What the last scan did not read whole: the job boards that the app can't read yet, for each country, and the sources that failed, each with the reason. */
export function Unread({ shell: { t, settings }, boards, missing, close }: Props) {
  const countries = unreadBoards(settings.language, missing);
  return (
    <TitledDialog name={t("discover.not_read.title")} closes={t("discover.follow.close")} close={close}>
      <div role="group" aria-label={t("discover.not_read.title")} tabIndex={0} className="scroll-pane -me-3.5 flex min-h-0 flex-col gap-4 pe-1">
        {countries.length > 0 && (
          <section className="flex flex-col gap-1">
            <h3 id="missing-boards" className={heading}>{t("discover.missing_title")}</h3>
            <ul aria-labelledby="missing-boards" className="flex flex-col gap-0.5 text-13 text-ink2">
              {countries.map(({ country, boards: names }) => (
                <li key={country}>
                  <span className="font-semibold">{t("discover.missing_country", { country })}</span> {names}
                </li>
              ))}
            </ul>
          </section>
        )}
        {boards.length > 0 && (
          <section className="flex flex-col">
            <h3 id="unread-sources" className={heading}>{t("discover.not_read.again")}</h3>
            <ul aria-labelledby="unread-sources" className="divide-y divide-line">
              {boards.map((board) => (
                <li key={board.url} className="flex items-center gap-3 py-2.5">
                  <Avatar company={companyName(board)} size="row" />
                  <div className="min-w-0 flex-1">
                    <p dir="auto" className="truncate text-14 font-semibold">{companyName(board)}</p>
                    <p className="text-12.5 text-ink3">{boardName(board.source)}</p>
                    <p className="text-12.5 text-ink3">{t(`error.${board.failure}`)}</p>
                  </div>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
    </TitledDialog>
  );
}
