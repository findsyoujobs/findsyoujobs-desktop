import type { UnreadBoard } from "../api/types";
import { Avatar } from "../Avatar";
import { TitledDialog } from "../Dialog";
import type { Ready } from "../shell";
import { boardName, companyName } from "./words";

/** The job boards that the last scan did not read whole, each with the reason. */
export function Unread({ shell: { t }, boards, close }: { shell: Ready; boards: readonly UnreadBoard[]; close: () => void }) {
  return (
    <TitledDialog name={t("discover.unread_title")} closes={t("discover.follow.close")} close={close}>
      <ul aria-label={t("discover.unread_title")} tabIndex={0} className="scroll-pane -me-3.5 min-h-0 divide-y divide-line pe-1">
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
    </TitledDialog>
  );
}
