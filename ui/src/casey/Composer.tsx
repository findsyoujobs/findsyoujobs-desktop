import { CoreError } from "../api/client";
import type { ChatCard } from "../api/types";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { ChatsState, ChatsStore } from "./chats";
import type { Answers } from "./model";
import type { View } from "./view";

export type Chosen = "model" | "level" | undefined;
type Props = { shell: Ready; store: ChatsStore; state: ChatsState; card: ChatCard | undefined; answers: Answers; view: View; open: (menu: Chosen) => void; chosen: Chosen };

const round = "ms-auto grid size-8 shrink-0 place-items-center rounded-full";

type ChipProps = { icon: IconName; words: string; title: string; isOpen: boolean; isWhole?: boolean; tone?: "warn" | "bad" | undefined; press: () => void };

/** A round button that opens a menu. With a `tone`, a dot takes the place of its icon. With `isWhole`, the words are never cut. */
function Chip({ icon, words, title, isOpen, isWhole = false, tone, press }: ChipProps) {
  const look = { warn: "text-warnInk ring-active", bad: "text-ink2 ring-bad", none: "text-ink2 ring-line" }[tone ?? "none"];
  return (
    <button type="button" title={title} aria-label={`${title}: ${words}`} aria-haspopup="menu" aria-expanded={isOpen} onClick={press} className={`flex h-7 ${isWhole ? "shrink-0" : "min-w-0"} items-center gap-[5px] rounded-full bg-panel px-[9px] text-12 font-semibold ring-1 ${look}`}>
      {tone === undefined ? <Icon name={icon} size={13} /> : <span className={`size-[7px] shrink-0 rounded-full ${tone === "warn" ? "bg-active" : "bg-bad"}`} />}
      <span className="truncate">{words}</span>
      <Icon name="down" size={12} />
    </button>
  );
}

/** Where the user writes to Casey. While Casey works, the button stops it, and Enter still adds a message. */
export function Composer({ shell: { t, settings }, store, state: { drafts, failed, opened }, card, answers, view, open, chosen }: Props) {
  const id = opened?.id;
  const operation = card?.turn?.operation_id;
  const text = id === undefined ? "" : (drafts.get(id) ?? "");
  const hasNone = answers.state === "none";
  const model = "model" in answers ? answers.model : t(hasNone ? "models.no_model" : "models.pick");
  return (
    <div className="flex flex-col gap-2 border-t border-line px-3.5 pt-2.5 pb-3">
      <p className="flex items-center gap-1.5 text-11.5 text-mute">
        <Icon name="eye" size={13} />
        <span dir="auto">{t("casey.sees", { view: view.words })}</span>
      </p>
      {failed && id !== undefined && (
        <p role="alert" className="text-12.5 leading-1.45 text-bad">
          {t(`error.${failed.error instanceof CoreError ? failed.error.code : "unexpected"}`)}
        </p>
      )}
      <form
        onSubmit={(event) => {
          event.preventDefault();
          if (id !== undefined && text.trim() !== "") store.send(id, view.sees);
        }}
        className={`flex flex-col gap-2 rounded-[18px] bg-fill ps-3.5 pe-2.5 pt-2.5 pb-2 ${hasNone ? "ring-1 ring-active" : ""}`}
      >
        <input
          aria-label={t("casey.message")}
          placeholder={t(operation === undefined ? "casey.ask" : "casey.add")}
          readOnly={id === undefined}
          dir="auto"
          value={text}
          onChange={({ target }) => id !== undefined && store.write(id, target.value)}
          className="bg-transparent py-0.5 text-14 outline-none placeholder:text-ink3"
        />
        <div className="flex items-center gap-1.5">
          <Chip icon="spark" words={model} title={t("casey.model_title")} isOpen={chosen === "model"} tone={hasNone ? "warn" : answers.state === "refused" ? "bad" : undefined} press={() => open("model")} />
          {card && <Chip icon="shield" words={t(`casey.level.${card.level}`)} title={t("casey.level_title")} isOpen={chosen === "level"} isWhole press={() => open("level")} />}
          {operation === undefined ? (
            <button type="submit" aria-label={t("casey.send")} title={t("casey.send")} disabled={hasNone} className={`${round} ${hasNone ? "bg-segTodo text-mute" : "bg-acc text-white"}`}>
              <Icon name="up" size={15} />
            </button>
          ) : (
            <button type="button" aria-label={t("casey.stop")} title={t("casey.stop")} onClick={() => store.stop(operation)} className={`${round} bg-ink text-bg`}>
              <Icon name="stop" size={14} />
            </button>
          )}
        </div>
      </form>
      <p className="text-11.5 leading-1.45 text-mute">{joined(t(settings.autopilot_apply ? "casey.autopilot_on" : "casey.autopilot_off"), hasNone ? t("casey.waits_model") : "", t("casey.change_it"))}</p>
    </div>
  );
}
