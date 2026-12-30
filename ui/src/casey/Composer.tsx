import { CoreError } from "../api/client";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { ChatsState, ChatsStore } from "./chats";
import type { View } from "./view";

type Props = { shell: Ready; store: ChatsStore; state: ChatsState; id: string | undefined; operation: string | undefined; view: View };

const round = "ms-auto grid size-8 shrink-0 place-items-center rounded-full";

/** Where the user writes to Casey. While Casey works, the button stops it, and Enter still adds a message. */
export function Composer({ shell: { t, settings }, store, state: { drafts, failed }, id, operation, view }: Props) {
  const text = id === undefined ? "" : (drafts.get(id) ?? "");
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
        className="flex flex-col gap-2 rounded-[18px] bg-fill ps-3.5 pe-2.5 pt-2.5 pb-2"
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
          {operation === undefined ? (
            <button type="submit" aria-label={t("casey.send")} title={t("casey.send")} className={`${round} bg-acc text-white`}>
              <Icon name="up" size={15} />
            </button>
          ) : (
            <button type="button" aria-label={t("casey.stop")} title={t("casey.stop")} onClick={() => store.stop(operation)} className={`${round} bg-ink text-bg`}>
              <Icon name="stop" size={14} />
            </button>
          )}
        </div>
      </form>
      <p className="text-11.5 leading-1.45 text-mute">{joined(t(settings.autopilot_apply ? "casey.autopilot_on" : "casey.autopilot_off"), t("casey.change_it"))}</p>
    </div>
  );
}
