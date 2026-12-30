import { type FormEvent, useState } from "react";
import type { ChatCard } from "../api/types";
import { Face } from "../Casey";
import { Dialog } from "../Dialog";
import { count } from "../discover/words";
import { Icon, type IconName } from "../icons";
import { field, stepQuiet, stepStrong } from "../settings/controls";
import { byAge, cardsOf, faceOf, nameOf, spoken, when } from "./cards";
import type { ChatsStore } from "./chats";
import type { Side } from "./Rail";

const small = "grid size-7 shrink-0 place-items-center rounded-lg text-ink3";

type ManageProps = Pick<Side, "shell" | "store"> & { card: ChatCard; close: () => void };

function Rename({ shell: { t }, store, card, close }: ManageProps) {
  function save(event: FormEvent<HTMLFormElement>): void {
    event.preventDefault();
    const title = new FormData(event.currentTarget).get("title");
    if (typeof title !== "string" || title.trim() === "") return;
    store.rename(card.id, title.trim());
    close();
  }

  return (
    <Dialog name={t("casey.rename")} panel="w-full max-w-[420px] rounded-[18px]" close={close}>
      <form onSubmit={save} className="flex flex-col gap-3 p-5">
        <label className="flex flex-col gap-1.5 text-13 font-semibold">
          {t("casey.name")}
          <input name="title" dir="auto" maxLength={60} defaultValue={card.title} className={field} />
        </label>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={close} className={stepQuiet}>{t("resume.cancel")}</button>
          <button type="submit" className={stepStrong}>{t("resume.save")}</button>
        </div>
      </form>
    </Dialog>
  );
}

function Delete({ shell: { t }, store, card, close }: ManageProps) {
  return (
    <Dialog name={t("casey.delete")} panel="w-full max-w-[420px] rounded-[18px]" close={close}>
      <div className="flex flex-col gap-3 p-5">
        <p dir="auto" className="text-14 leading-1.5 font-semibold">{t("casey.delete_line", { chat: nameOf(t, card) })}</p>
        <div className="flex justify-end gap-2">
          <button type="button" onClick={close} className={stepQuiet}>{t("resume.cancel")}</button>
          <button
            type="button"
            onClick={() => {
              store.remove(card.id);
              close();
            }}
            className="min-h-[34px] shrink-0 rounded-[9px] bg-badSoft px-3.5 text-13 font-bold text-bad"
          >
            {t("casey.delete")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}

/** The chats as rows, with the way to rename or delete the open one. `job` is the one on the screen behind Casey. */
export function List({ shell, store, state, showsOlder, showOlder, job, collapse }: Side & { job: string | null; collapse: () => void }) {
  const { t, settings: { language } } = shell;
  const [menu, setMenu] = useState<"open" | "rename" | "delete">();
  const { newer, older, hidden } = byAge(state);
  const opened = cardsOf(state).find(({ id }) => id === state.opened?.id);
  const close = (): void => setMenu(undefined);

  function tag(icon: IconName, words: string, look: string) {
    return (
      <span className={`flex h-[18px] items-center gap-1 self-start rounded-full px-[7px] text-10.5 font-bold ${look}`}>
        <Icon name={icon} size={11} />
        {words}
      </span>
    );
  }

  function row(card: ChatCard) {
    const isOpen = card.id === state.opened?.id;
    const face = faceOf(card, isOpen);
    const said = card.last_error === null ? card.last_text : t(`error.${card.last_error}`);
    const line = [card.job?.company, said].filter(Boolean).join(" · ");
    return (
      <button key={card.id} type="button" aria-label={[spoken(shell, card, isOpen), line].filter(Boolean).join(", ")} aria-current={isOpen} onClick={() => store.select(card.id)} className={`flex shrink-0 items-start gap-[9px] rounded-xl p-2 text-start ${isOpen ? "bg-panel ring-1 ring-line" : ""}`}>
        <span className="grid shrink-0 place-items-center pt-px">
          <Face face={card.face} size={34} state={face} />
        </span>
        <span className="flex min-w-0 flex-1 flex-col gap-0.5">
          <span className="flex items-baseline gap-1.5">
            <span dir="auto" className={`min-w-0 flex-1 truncate text-13 ${face === "unread" ? "font-extrabold" : "font-semibold"}`}>{card.job?.title ?? nameOf(t, card)}</span>
            <span className="shrink-0 text-10.5 font-medium text-ink3">{when(language, card.updated_at)}</span>
          </span>
          <span dir="auto" className="line-clamp-2 text-11.5 leading-1.35 text-ink3">{line}</span>
          {card.turn !== null && tag("refresh", t("casey.busy"), "bg-accSoft text-accText")}
          {card.turn === null && card.job !== null && card.job.id === job && tag("briefcase", t("casey.this_job"), "bg-fill text-ink2")}
        </span>
      </button>
    );
  }

  return (
    <div className="relative flex w-[217px] shrink-0 flex-col border-e border-line bg-listBg">
      <div className="flex items-center gap-1 ps-3.5 pe-2 pt-[13px] pb-2">
        <h2 className="flex-1 text-13 font-extrabold">{t("casey.chats")}</h2>
        <button type="button" aria-label={t("casey.more")} title={t("casey.more")} aria-expanded={menu === "open"} disabled={opened === undefined} onClick={() => setMenu(menu === "open" ? undefined : "open")} className={small}>
          <Icon name="more" size={15} />
        </button>
        <button type="button" aria-label={t("casey.collapse")} title={t("casey.collapse")} onClick={collapse} className={small}>
          <Icon name="sidebar" size={15} />
        </button>
      </div>
      {menu === "open" && opened && (
        <div className="absolute end-2 top-11 z-[1] flex min-w-32 flex-col rounded-xl bg-win p-1 shadow-winSh *:rounded-lg *:px-3 *:py-2 *:text-start *:text-13 *:font-semibold">
          {opened.job === null && <button type="button" onClick={() => setMenu("rename")}>{t("casey.rename")}</button>}
          <button type="button" onClick={() => setMenu("delete")} className="text-bad">{t("casey.delete")}</button>
        </div>
      )}
      {menu === "rename" && opened && <Rename shell={shell} store={store} card={opened} close={close} />}
      {menu === "delete" && opened && <Delete shell={shell} store={store} card={opened} close={close} />}
      <div className="px-2.5 pb-2">
        <button type="button" onClick={store.start} className="flex h-[34px] w-full items-center justify-center gap-1.5 rounded-[10px] bg-panel text-13 font-semibold ring-1 ring-line">
          <Icon name="plus" size={15} />
          {t("casey.new")}
        </button>
      </div>
      <div className="scroll-pane -me-0.5 flex min-h-0 flex-1 flex-col gap-0.5 ps-2 pt-px pb-2.5">
        {newer.map(row)}
        {hidden > 0 && (
          <button type="button" aria-expanded={showsOlder} onClick={() => showOlder(!showsOlder)} className="mt-2 flex shrink-0 items-center gap-1.5 px-2 py-1.5 text-start text-10.5 font-bold text-ink3 uppercase">
            <span className="tracking-menu">{t("casey.older")}</span>
            <span>{count(language, hidden)}</span>
            <span className={`ms-auto ${showsOlder ? "" : "-rotate-90 rtl:rotate-90"}`}>
              <Icon name="down" size={12} />
            </span>
          </button>
        )}
        {showsOlder &&
          older.map((card) => (
            <button key={card.id} type="button" onClick={() => store.select(card.id)} className="flex shrink-0 items-center gap-[9px] rounded-xl px-2 py-[7px] text-start">
              <span className="opacity-80">
                <Face face={card.face} size={28} state="idle" />
              </span>
              <span dir="auto" className="min-w-0 flex-1 truncate text-12.5 font-medium">{nameOf(t, card)}</span>
              <span className="shrink-0 text-10.5 text-ink3">{when(language, card.updated_at)}</span>
            </button>
          ))}
        {showsOlder && hidden > older.length && (
          <button type="button" onClick={store.more} className="shrink-0 px-2 py-1.5 text-start text-12 font-semibold text-accText">
            {t("casey.older")}
          </button>
        )}
      </div>
    </div>
  );
}
