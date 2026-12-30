import { type CSSProperties, useState, useSyncExternalStore } from "react";
import type { ChatCard, ChatMessage } from "../api/types";
import { Casey, Face, type FaceState, type Pose } from "../Casey";
import { count } from "../discover/words";
import { Dialog } from "../Dialog";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { ChatsState, ChatsStore } from "./chats";
import { Composer } from "./Composer";
import { Messages } from "./Messages";
import type { View } from "./view";

type Props = { shell: Ready; store: ChatsStore; view: View };

function cardsOf({ list }: ChatsState): readonly ChatCard[] {
  return list.phase === "listed" ? list.chats : [];
}

function stateOf({ turn, is_unread }: ChatCard): FaceState {
  if (turn !== null) return "working";
  return is_unread ? "unread" : "idle";
}

function nameOf(t: Translate, { title }: ChatCard): string {
  return title === "" ? t("casey.new") : title;
}

/** When the user asked for what the turn does now. */
function askedAt(messages: readonly ChatMessage[], turn: string): number | undefined {
  const first = messages.findIndex(({ turn_id }) => turn_id === turn);
  const before = first === -1 ? messages : messages.slice(0, first);
  return before.filter(({ role }) => role === "user").at(-1)?.created_at;
}

/** "working for 6s", which the page's style counts on, so no timer runs. */
function Working({ t, since }: { t: Translate; since: number }) {
  const [delay] = useState(() => `${(since - Date.now()) / 1000}s`);
  const [before, after] = t("casey.working", { seconds: "\n" }).split("\n");
  return (
    <span>
      {before}
      <span className="seconds" style={{ "--since": delay } as CSSProperties} />
      {after}
    </span>
  );
}

type HeaderProps = { t: Translate; card: ChatCard | undefined; messages: readonly ChatMessage[] | undefined; close: () => void };

/** `messages` are undefined while the chat loads. */
function Header({ t, card, messages, close }: HeaderProps) {
  const since = card?.turn && messages ? askedAt(messages, card.turn.operation_id) : undefined;
  const state = !messages ? "idle" : card?.turn ? "working" : "open";
  return (
    <div className="flex min-h-[63px] items-center gap-2.5 border-b border-line ps-4 pe-3 pt-3 pb-2.5">
      {card && (
        <span className={`grid shrink-0 ${state === "open" ? "" : "px-0.5 pb-0.5"}`}>
          <Face face={card.face} size={34} state={state} />
        </span>
      )}
      <div className="min-w-0 flex-1">
        <h2 dir="auto" className="truncate text-15 font-extrabold">{card ? nameOf(t, card) : t("casey.new")}</h2>
        <p className="-me-1.5 flex items-center gap-1.5 text-12 text-mute">
          <span aria-hidden="true" className={`size-[7px] shrink-0 rounded-full ${since === undefined ? "bg-mute" : "bg-accText"}`} />
          <span className="truncate">{since === undefined ? t(messages ? "casey.idle" : "casey.opening") : <Working key={since} t={t} since={since} />}</span>
        </p>
      </div>
      <button type="button" aria-label={t("casey.close")} title={t("casey.close")} onClick={close} className="grid size-8 shrink-0 place-items-center rounded-lg text-ink3">
        <Icon name="minus" size={15} />
      </button>
    </div>
  );
}

function Rail({ t, store, state }: { t: Translate; store: ChatsStore; state: ChatsState }) {
  return (
    <div className="relative w-[69px] shrink-0 border-e border-line bg-listBg">
      <div className="scroll-pane absolute inset-y-0 start-0 z-[1] flex w-[78px] flex-col items-center gap-2 py-3.5">
        <button type="button" aria-label={t("casey.new")} title={t("casey.new")} onClick={store.start} className="mb-1 grid size-10 shrink-0 place-items-center rounded-xl bg-panel text-ink2 ring-1 ring-line">
          <Icon name="plus" size={17} />
        </button>
        {state.list.phase === "loading" && [0, 1, 2, 3].map((face) => <span key={face} className="size-10 shrink-0 rounded-full bg-fill" />)}
        {cardsOf(state).map((card) => {
          const isOpen = card.id === state.opened?.id;
          const face = isOpen ? "open" : stateOf(card);
          const name = face === "idle" ? nameOf(t, card) : t(`casey.face.${face}`, { chat: nameOf(t, card) });
          return (
            <button key={card.id} type="button" aria-label={name} title={name} aria-current={isOpen} onClick={() => store.select(card.id)} className={`grid shrink-0 place-items-center rounded-full ${isOpen ? "" : "h-[45px] pb-0.5"}`}>
              <Face face={card.face} size={40} state={face} />
            </button>
          );
        })}
      </div>
    </div>
  );
}

function poseOf(cards: readonly ChatCard[]): Pose {
  if (cards.some(({ turn }) => turn !== null)) return "think";
  return cards.some(({ mood, is_unread }) => mood === "joy" && is_unread) ? "joy" : "wink";
}

function Bubble({ shell: { t, settings }, store, state }: { shell: Ready; store: ChatsStore; state: ChatsState }) {
  const unread = state.list.phase === "listed" ? state.list.unread : 0;
  return (
    <div className="fixed end-[22px] bottom-[22px] z-[5]">
      <button type="button" aria-label={t("casey.open")} title={t("casey.open")} aria-haspopup="dialog" onClick={store.open} className="block rounded-full bg-bg shadow-bubble">
        <span className="grid size-16 place-items-center rounded-full bg-accSoft">
          <Casey width={46} pose={poseOf(cardsOf(state))} />
        </span>
      </button>
      <p aria-live="polite">
        {unread > 0 && (
          <span className="pointer-events-none absolute -end-0.5 -top-0.5 grid h-5 min-w-5 place-items-center rounded-full bg-bad px-1 text-11.5 font-bold text-panel ring-2 ring-bg">
            <span aria-hidden="true">{count(settings.language, unread)}</span>
            <span className="sr-only">{t("casey.unread", { count: unread, number: count(settings.language, unread) })}</span>
          </span>
        )}
      </p>
    </div>
  );
}

/** Casey's bubble on every screen, and its window over the screen behind it. */
export function CaseyWindow({ shell, store, view }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const { opened, isOpen, failed } = state;
  const chat = opened?.detail.phase === "found" ? opened.detail.chat : undefined;
  const card = chat?.card ?? cardsOf(state).find(({ id }) => id === opened?.id);
  return (
    <>
      <Bubble shell={shell} store={store} state={state} />
      {isOpen && (
        <Dialog name={t("applications.by.agent")} popover panel="absolute inset-y-3 end-3 flex w-[452px] overflow-hidden rounded-[22px]" close={store.close}>
          <Rail t={t} store={store} state={state} />
          <div className="flex min-w-0 flex-1 flex-col bg-win">
            <Header t={t} card={card} messages={chat?.messages} close={store.close} />
            <div role="log" aria-label={t("applications.by.agent")} tabIndex={0} className="scroll-pane flex min-h-0 flex-1 flex-col gap-2 py-2.5 ps-3.5 pe-1">
              <Messages t={t} store={store} opened={opened} failed={failed} />
            </div>
            <Composer shell={shell} store={store} state={state} id={opened?.id} operation={card?.turn?.operation_id} view={view} />
          </div>
        </Dialog>
      )}
    </>
  );
}
