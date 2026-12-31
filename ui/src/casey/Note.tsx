import type { Nudge } from "../api/types";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";

type Props = { shell: Ready; nudge: Nudge; follow: (nudge: Nudge) => void; hide: () => void };

function wordsOf({ t, settings: { language } }: Ready, nudge: Nudge): string {
  switch (nudge.type) {
    case "reply":
      return t("casey.nudge_reply", { company: nudge.company });
    case "great_fit":
      return t("casey.nudge_fit", { job: t("casey.at", { title: nudge.title, company: nudge.company }), score: count(language, nudge.score) });
    case "new_jobs":
      return t("casey.nudge_new", { number: count(language, nudge.number) });
  }
}

/** Today's nudge beside the bubble. A press opens what it tells about. */
export function Note({ shell, nudge, follow, hide }: Props) {
  const { t } = shell;
  return (
    <div className="absolute end-[78px] bottom-2 flex w-[272px] items-start rounded-[14px] bg-win shadow-winSh">
      <button
        type="button"
        dir="auto"
        onClick={() => {
          hide();
          follow(nudge);
        }}
        className="min-w-0 flex-1 rounded-[14px] py-3 ps-3.5 text-start text-13.5 leading-1.45 font-semibold wrap-anywhere"
      >
        {wordsOf(shell, nudge)}
      </button>
      <button type="button" aria-label={t("holds.hide")} title={t("holds.hide")} onClick={hide} className="m-1.5 grid size-8 shrink-0 place-items-center rounded-lg text-ink3">
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}
