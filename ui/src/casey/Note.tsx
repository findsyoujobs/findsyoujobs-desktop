import type { Nudge } from "../api/types";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";

type Props = { shell: Ready; nudge: Nudge; follow: (nudge: Nudge) => void; hide: () => void };

/** The news, and what a press opens. */
function wordsOf({ t, settings: { language } }: Ready, nudge: Nudge): [string, string] {
  switch (nudge.type) {
    case "reply":
      return [t("casey.nudge_reply", { company: nudge.company }), t("live.application")];
    case "great_fit":
      return [t("casey.nudge_fit", { job: t("casey.at", { title: nudge.title, company: nudge.company }), score: count(language, nudge.score) }), t("casey.nudge_fit_open")];
    case "new_jobs":
      return [t("casey.nudge_new", { number: count(language, nudge.number) }), t("casey.nudge_new_open")];
  }
}

/** Today's nudge beside the bubble. A press opens what it tells about. */
export function Note({ shell, nudge, follow, hide }: Props) {
  const { t } = shell;
  const [news, opens] = wordsOf(shell, nudge);
  return (
    <div className="absolute end-[78px] bottom-0 flex w-[272px] items-start rounded-[18px] rounded-ee-[6px] bg-win shadow-winSh">
      <button
        type="button"
        dir="auto"
        onClick={() => {
          hide();
          follow(nudge);
        }}
        className="flex min-w-0 flex-1 flex-col gap-1 rounded-[18px] py-3 ps-[15px] text-start wrap-anywhere"
      >
        <span className="text-13.5 leading-1.45 font-semibold">{news}</span>
        <span className="text-12.5 font-bold text-accText">{opens}</span>
      </button>
      <button type="button" aria-label={t("holds.hide")} title={t("holds.hide")} onClick={hide} className="m-1.5 grid size-8 shrink-0 place-items-center rounded-lg text-ink3">
        <Icon name="x" size={14} />
      </button>
    </div>
  );
}
