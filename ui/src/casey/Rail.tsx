import type { ChatCard } from "../api/types";
import { Face } from "../Casey";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { byAge, faceOf, spoken } from "./cards";
import type { ChatsState, ChatsStore } from "./chats";

export type Side = { shell: Ready; store: ChatsStore; state: ChatsState; showsOlder: boolean; showOlder: (shows: boolean) => void };

/** The chats as 1 column of faces. */
export function Rail({ shell, store, state, showsOlder, showOlder }: Side) {
  const { t, settings } = shell;
  const { newer, older, hidden } = byAge(state);

  function face(card: ChatCard, size: number, isOlder = false) {
    const isOpen = card.id === state.opened?.id;
    const name = spoken(shell, card, isOpen, isOlder);
    return (
      <button key={card.id} type="button" aria-label={name} title={name} aria-current={isOpen} onClick={() => store.select(card.id)} className={`grid shrink-0 place-items-center rounded-full ${isOpen ? "" : isOlder ? "h-[41px] pb-0.5 opacity-75" : "h-[45px] pb-0.5"}`}>
        <Face face={card.face} size={size} state={faceOf(card, isOpen)} />
      </button>
    );
  }

  return (
    <div className="relative w-[69px] shrink-0 border-e border-line bg-listBg">
      <div className="scroll-pane absolute inset-y-0 start-0 z-[1] flex w-[78px] flex-col items-center gap-2 py-3.5">
        <button type="button" aria-label={t("casey.new")} title={t("casey.new")} onClick={store.start} className="mb-1 grid size-10 shrink-0 place-items-center rounded-xl bg-panel text-ink2 ring-1 ring-line">
          <Icon name="plus" size={17} />
        </button>
        {state.list.phase === "loading" && [0, 1, 2, 3].map((place) => <span key={place} className="size-10 shrink-0 rounded-full bg-fill" />)}
        {newer.map((card) => face(card, 40))}
        {hidden > 0 && (
          <button type="button" aria-label={t("casey.older")} title={t("casey.older")} aria-expanded={showsOlder} onClick={() => showOlder(!showsOlder)} className="mt-1 flex h-[30px] w-11 shrink-0 items-center justify-center gap-0.5 border-t border-line text-11 font-bold text-ink3">
            <span className={showsOlder ? "" : "-rotate-90 rtl:rotate-90"}>
              <Icon name="down" size={12} />
            </span>
            {count(settings.language, hidden)}
          </button>
        )}
        {showsOlder && older.map((card) => face(card, 36, true))}
        {showsOlder && hidden > older.length && (
          <button type="button" aria-label={t("casey.older")} title={t("casey.older")} onClick={store.more} className="grid size-8 shrink-0 place-items-center rounded-lg text-ink3">
            <Icon name="more" size={15} />
          </button>
        )}
      </div>
    </div>
  );
}
