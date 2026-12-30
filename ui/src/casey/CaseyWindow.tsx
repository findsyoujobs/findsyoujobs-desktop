import { type CSSProperties, useState, useSyncExternalStore } from "react";
import type { ChatCard, ChatMessage } from "../api/types";
import { Casey, Face, type Pose } from "../Casey";
import { count } from "../discover/words";
import { Dialog } from "../Dialog";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { cardsOf, nameOf } from "./cards";
import type { ChatsState, ChatsStore } from "./chats";
import { Composer } from "./Composer";
import { List } from "./List";
import { Messages } from "./Messages";
import { Rail, type Side } from "./Rail";
import type { View } from "./view";

type Props = { shell: Ready; store: ChatsStore; view: View; wide: boolean };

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

type HeaderProps = { t: Translate; card: ChatCard | undefined; messages: readonly ChatMessage[] | undefined; isBig: boolean; resize: (() => void) | undefined; close: () => void };

const button = "grid size-8 shrink-0 place-items-center rounded-lg text-ink3";

/** `messages` are undefined while the chat loads. A narrow window has no `resize`. */
function Header({ t, card, messages, isBig, resize, close }: HeaderProps) {
  const size = t(isBig ? "casey.shrink" : "casey.expand");
  const since = card?.turn && messages ? askedAt(messages, card.turn.operation_id) : undefined;
  const state = !messages ? "idle" : card?.turn ? "working" : "open";
  const line = !messages ? t("casey.opening") : card?.job ? t("casey.about", { company: card.job.company }) : t("casey.idle");
  return (
    <div className="flex min-h-[63px] items-center gap-2.5 border-b border-line ps-4 pe-3 pt-3 pb-2.5">
      {card && (
        <span className={`grid shrink-0 ${state === "open" ? "" : "px-0.5 pb-0.5"}`}>
          <Face face={card.face} size={34} state={state} />
        </span>
      )}
      <div className="min-w-0 flex-1">
        <h2 dir="auto" className="truncate text-15 font-extrabold">{card ? (card.job?.title ?? nameOf(t, card)) : t("casey.new")}</h2>
        <p className="-me-1.5 flex items-center gap-1.5 text-12 text-mute">
          <span aria-hidden="true" className={`size-[7px] shrink-0 rounded-full ${since === undefined && !card?.job ? "bg-mute" : "bg-accText"}`} />
          <span className="truncate">{since === undefined ? line : <Working key={since} t={t} since={since} />}</span>
        </p>
      </div>
      {resize && (
        <button type="button" aria-label={size} title={size} onClick={resize} className={button}>
          <Icon name={isBig ? "minus" : "expand"} size={15} />
        </button>
      )}
      <button type="button" aria-label={t("casey.close")} title={t("casey.close")} onClick={close} className={button}>
        <Icon name="minus" size={15} />
      </button>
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

type Size = "rail" | "list" | "big";

const widths = { rail: "w-[452px] [--mine-most:316px] [--casey-most:326px]", list: "w-[600px] [--mine-most:316px] [--casey-most:326px]", big: "w-[916px] [--mine-most:346px] [--casey-most:366px]" };

/** Casey's bubble on every screen, and its window over the screen behind it. */
export function CaseyWindow({ shell, store, view, wide }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const [picked, setSize] = useState<Size>("rail");
  const [showsOlder, showOlder] = useState(false);
  const size = wide ? picked : "rail";
  const { opened, isOpen, failed } = state;
  const chat = opened?.detail.phase === "found" ? opened.detail.chat : undefined;
  const card = chat?.card ?? cardsOf(state).find(({ id }) => id === opened?.id);
  const side: Side = { shell, store, state, showsOlder, showOlder };
  return (
    <>
      <Bubble shell={shell} store={store} state={state} />
      {isOpen && (
        <Dialog name={t("applications.by.agent")} popover panel={`absolute inset-y-3 end-3 flex overflow-hidden rounded-[22px] ${widths[size]}`} close={store.close}>
          {size === "rail" ? <Rail {...side} /> : <List {...side} job={view.sees.job_id ?? null} collapse={() => setSize("rail")} />}
          <div className="flex min-w-0 flex-1 flex-col bg-win">
            <Header t={t} card={card} messages={chat?.messages} isBig={size === "big"} resize={wide ? () => setSize(size === "big" ? "list" : "big") : undefined} close={store.close} />
            <div role="log" aria-label={t("applications.by.agent")} tabIndex={0} className="scroll-pane flex min-h-0 flex-1 flex-col gap-2 py-2.5 ps-3.5 pe-1">
              {size !== "big" && chat && (chat.messages.length > 0 || chat.card.job) && <div className="mt-auto" />}
              <Messages t={t} store={store} opened={opened} failed={failed} view={view} />
            </div>
            <Composer shell={shell} store={store} state={state} id={opened?.id} operation={card?.turn?.operation_id} view={view} />
          </div>
        </Dialog>
      )}
    </>
  );
}
