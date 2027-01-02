import { type ReactNode, useState, useSyncExternalStore } from "react";
import type { Chat, ChatCard, Nudge } from "../api/types";
import { Casey, Face, type Pose } from "../Casey";
import { count } from "../discover/words";
import { Dialog } from "../Dialog";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { ModelsStore } from "../settings/models";
import type { Ready } from "../shell";
import { Held, NoModel, type Place, Refused } from "./Alert";
import { askedAt } from "./blocks";
import { cardsOf, nameOf } from "./cards";
import type { ChatsState, ChatsStore } from "./chats";
import { type Chosen, Composer } from "./Composer";
import { LevelMenu } from "./LevelMenu";
import { List } from "./List";
import { Messages } from "./Messages";
import { answersOf, stoppedBy } from "./model";
import { ModelMenu } from "./ModelMenu";
import { Note } from "./Note";
import { Rail, type Side } from "./Rail";
import type { View } from "./view";
import { Working } from "./Working";

type Props = { shell: Ready; store: ChatsStore; models: ModelsStore; view: View; wide: boolean; hasField: boolean; open: (place: Place) => void; follow: (nudge: Nudge) => void };

type HeaderProps = { t: Translate; card: ChatCard | undefined; chat: Chat | undefined; stopped: ReturnType<typeof stoppedBy>; isBig: boolean; resize: (() => void) | undefined; close: () => void };

const button = "grid size-8 shrink-0 place-items-center rounded-lg text-ink3";

const dots = { no_model: "bg-active", limit: "bg-active", paused: "bg-active", refused: "bg-bad" } as const;

/** `chat` is undefined while it loads, and `stopped` says what Casey waits for. A narrow window has no `resize`. */
function Header({ t, card, chat, stopped, isBig, resize, close }: HeaderProps) {
  const size = t(isBig ? "casey.shrink" : "casey.expand");
  const since = card?.turn && chat && !stopped ? askedAt(chat.messages, card.turn.operation_id) : undefined;
  const state = !chat || stopped ? "idle" : card?.turn ? "working" : "open";
  const line = !chat ? t("casey.opening") : stopped ? t(`casey.${stopped}`) : card?.job ? t("casey.about", { company: card.job.company }) : t("casey.idle");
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
          <span aria-hidden="true" className={`size-[7px] shrink-0 rounded-full ${stopped ? dots[stopped] : since === undefined && !card?.job ? "bg-mute" : "bg-accText"}`} />
          <span className="truncate">{since === undefined ? line : <Working key={since} words={t("casey.working", { seconds: "\n" })} since={since} />}</span>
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

function Bubble({ shell, store, state, follow }: Pick<Props, "shell" | "store" | "follow"> & { state: ChatsState }) {
  const { t, settings } = shell;
  const unread = state.list.phase === "listed" ? state.list.unread : 0;
  return (
    <div ref={store.appear} className="fixed end-[22px] bottom-[22px] z-[5]">
      <div aria-live="polite">
        {state.nudge && !state.isOpen && <Note shell={shell} nudge={state.nudge} follow={follow} hide={store.hideNudge} />}
      </div>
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

/** Casey's bubble, and its window over the screen behind it. A screen that has a field for Casey shows no bubble. */
export function CaseyWindow({ shell, store, models, view, wide, hasField, open, follow }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const known = useSyncExternalStore(models.subscribe, models.read);
  const [picked, setSize] = useState<Size>("rail");
  const [showsOlder, showOlder] = useState(false);
  const [chosen, choose] = useState<Chosen>();
  const size = wide ? picked : "rail";
  const { opened, isOpen, failed } = state;
  const chat = opened?.detail.phase === "found" ? opened.detail.chat : undefined;
  const card = chat?.card ?? cardsOf(state).find(({ id }) => id === opened?.id);
  const answers = answersOf(known);
  const hold = chat?.waits_for;
  const stopped = stoppedBy(answers, hold, card?.turn != null && card.turn.state !== "waiting");
  const shut = (): void => choose(undefined);

  function pick(menu: Chosen): void {
    if (menu === "model") models.open();
    choose(menu);
  }

  function close(): void {
    shut();
    store.close();
  }

  function leaveFor(place: Place): void {
    close();
    open(place);
  }

  let alert: ReactNode;
  if (answers.state === "none") alert = <NoModel shell={shell} pick={() => pick("model")} open={leaveFor} />;
  else if (hold) alert = <Held shell={shell} hold={hold} open={leaveFor} />;
  else if (stopped && answers.state === "refused") alert = <Refused shell={shell} known={answers.known} pick={() => pick("model")} open={leaveFor} />;

  const side: Side = { shell, store, state, showsOlder, showOlder };
  return (
    <>
      {!hasField && <Bubble shell={shell} store={store} state={state} follow={follow} />}
      {isOpen && (
        <Dialog name={t("applications.by.agent")} popover panel={`absolute inset-y-3 end-3 flex overflow-hidden rounded-[22px] ${widths[size]}`} close={close}>
          {size === "rail" ? <Rail {...side} /> : <List {...side} job={view.sees.job_id ?? null} collapse={() => setSize("rail")} />}
          <div className="relative flex min-w-0 flex-1 flex-col bg-win">
            <Header t={t} card={card} chat={chat} stopped={stopped} isBig={size === "big"} resize={wide ? () => setSize(size === "big" ? "list" : "big") : undefined} close={close} />
            <div role="log" aria-label={t("applications.by.agent")} tabIndex={0} className="scroll-pane flex min-h-0 flex-1 flex-col gap-2 py-2.5 ps-3.5 pe-1">
              {size !== "big" && chat && (chat.messages.length > 0 || chat.card.job || alert) && <div className="mt-auto" />}
              <Messages shell={shell} store={store} models={known} opened={opened} failed={failed} view={view} alert={alert} />
            </div>
            <Composer shell={shell} store={store} state={state} card={card} answers={answers} view={view} open={pick} chosen={chosen} />
            {chosen === "model" && <ModelMenu shell={shell} store={models} settle={() => leaveFor("models")} close={shut} />}
            {chosen === "level" && card && (
              <LevelMenu
                t={t}
                level={card.level}
                pick={(level) => {
                  store.setLevel(card.id, level);
                  shut();
                }}
                close={shut}
              />
            )}
          </div>
        </Dialog>
      )}
    </>
  );
}
