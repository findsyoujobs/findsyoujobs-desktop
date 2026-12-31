import type { ChatCard } from "../api/types";
import type { FaceState } from "../Casey";
import type { Translate } from "../i18n/i18n";
import type { Ready } from "../shell";
import type { ChatsState } from "./chats";

const recent = 3 * 86_400_000;

export function cardsOf({ list }: ChatsState): readonly ChatCard[] {
  return list.phase === "listed" ? list.chats : [];
}

/** A chat about a job has the job's name. */
export function nameOf(t: Translate, { title, job }: ChatCard): string {
  if (job !== null) return t("casey.at", { title: job.title, company: job.company });
  return title === "" ? t("casey.new") : title;
}

export function faceOf({ turn, is_unread }: ChatCard, isOpen: boolean): FaceState {
  if (isOpen) return "open";
  if (turn !== null) return "working";
  return is_unread ? "unread" : "idle";
}

/** A chat's name with its state, such as "Today, working", or with its day for an `older` one. */
export function spoken({ t, settings: { language } }: Ready, card: ChatCard, isOpen: boolean, isOlder = false): string {
  const [face, chat] = [faceOf(card, isOpen), nameOf(t, card)];
  if (face !== "idle") return t(`casey.face.${face}`, { chat });
  return isOlder ? `${chat}, ${when(language, card.updated_at)}` : chat;
}

/** The older chats are those that nothing changed for 3 days. `hidden` counts them, also the ones the app has not asked for. */
export function byAge(state: ChatsState): { newer: ChatCard[]; older: ChatCard[]; hidden: number } {
  const cards = cardsOf(state);
  const since = Date.now() - recent;
  const older = cards.filter(({ id, turn, is_unread, updated_at }) => updated_at < since && turn === null && !is_unread && id !== state.opened?.id);
  const total = state.list.phase === "listed" ? state.list.total : 0;
  return { newer: cards.filter((card) => !older.includes(card)), older, hidden: older.length + total - cards.length };
}

/** The time of today, or the day before that. */
export function when(language: string, at: number): string {
  const isToday = new Date(at).toDateString() === new Date().toDateString();
  return new Intl.DateTimeFormat(language, isToday ? { hour: "numeric", minute: "2-digit" } : { month: "short", day: "numeric" }).format(at);
}
