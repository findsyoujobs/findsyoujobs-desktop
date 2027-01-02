import { useSyncExternalStore } from "react";
import type { Sees } from "../api/types";
import { Casey } from "../Casey";
import type { ChatsStore } from "../casey/chats";
import { Icon } from "../icons";
import type { Ready } from "../shell";

/** Where the user writes to Casey about the row: to the chat about its job, or to a new one. */
export function ToCasey({ shell: { t }, chats, job, sees, asks }: { shell: Ready; chats: ChatsStore; job?: string; sees: Sees; asks: string }) {
  const row = `row ${JSON.stringify(sees)}`;
  const text = useSyncExternalStore(chats.subscribe, chats.read).drafts.get(row) ?? "";
  const setText = (words: string) => chats.write(row, words);

  async function send(): Promise<void> {
    if (await chats.ask(job, text, sees)) setText("");
  }

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        if (text.trim() !== "") void send();
      }}
      className="flex h-[46px] items-center gap-2.5 rounded-[14px] bg-panel ps-2.5 pe-1.5 shadow-flat"
    >
      <button type="button" aria-label={t("casey.open")} title={t("casey.open")} onClick={() => chats.about(job)} className="shrink-0"><Casey width={26} pose="wink" /></button>
      <input aria-label={t("casey.message")} placeholder={asks} dir={text === "" ? undefined : "auto"} value={text} onChange={({ target }) => setText(target.value)} className="min-w-0 flex-1 bg-transparent text-13 outline-none placeholder:text-ink3 max-[1180px]:placeholder:text-12" />
      <button type="submit" aria-label={t("row.to_casey")} title={t("row.to_casey")} className="grid size-[34px] shrink-0 place-items-center rounded-[10px] bg-fill text-ink2"><Icon name="up" size={16} /></button>
    </form>
  );
}
