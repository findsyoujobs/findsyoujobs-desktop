import type { ReactNode } from "react";
import type { PeopleAccount, ReferralPerson, SentAsk } from "../api/types";
import { Avatar } from "../Avatar";
import { CloseButton } from "../applications/CloseButton";
import { Dialog } from "../Dialog";
import { count } from "../discover/words";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { ReferralsStore } from "./store";
import { chips, chipWords, mostInNote, type Row, stamp, stampDay } from "./words";

const title = "text-11.5 font-bold tracking-label text-ink3 uppercase";
const button = "flex min-h-8 items-center gap-1.5 rounded-[9px] bg-panel px-[13px] text-13 font-semibold shadow-flat";

/** Why an invite has no note, or that it has none by the candidate's own choice. */
function noNote(shell: Ready, { sent_at, spent_notes }: SentAsk): string {
  const { t, settings } = shell;
  if (spent_notes === null) return t("referrals.card.no_note");
  const number = count(settings.language, spent_notes);
  return sent_at === null ? t("referrals.card.notes_taken", { number }) : t("referrals.card.notes_gone", { number, when: stampDay(shell, sent_at) });
}

/** What the candidate has to know about the words of an ask. */
function about({ t, settings: { language } }: Ready, { kind, text, spent_notes }: SentAsk, name: string): string {
  if (kind === "message") return t("referrals.card.pool");
  if (text === "") return t("referrals.card.follows", { name, most: count(language, mostInNote) });
  const last = spent_notes === null ? [] : [t("referrals.card.last_note", { number: count(language, spent_notes) })];
  return [...last, t("referrals.card.facts")].join(" ");
}

function Words({ shell, ask, person }: { shell: Ready; ask: SentAsk; person: ReferralPerson }) {
  const { t, settings } = shell;
  const isBare = ask.kind === "invite" && ask.text === "";
  const name = ask.kind === "message" ? t(person.accepted_at === null ? "referrals.card.message" : "referrals.card.more") : t(isBare ? "referrals.card.bare" : "referrals.card.note");
  const when = ask.sent_at === null ? t(`referrals.card.${ask.state === "queued" ? "queued" : "unsent"}`) : stamp(shell, ask.sent_at);
  const number = count(settings.language, ask.text.length);
  const size = ask.kind === "message" ? t("referrals.card.long", { number }) : t("referrals.card.short", { number, most: count(settings.language, mostInNote) });
  return (
    <li className="flex flex-col gap-[7px] rounded-[14px] bg-bg px-3.5 py-[13px]">
      <p className="flex flex-wrap items-baseline gap-2">
        <span className="text-13.5 font-bold">{name}</span>
        <span className="text-12 text-mute">{isBare ? when : `${when} · ${size}`}</span>
      </p>
      <blockquote dir="auto" className="rounded-[10px] bg-panel px-3 py-2.5 text-13 leading-1.55 whitespace-pre-wrap shadow-flat">{isBare ? noNote(shell, ask) : ask.text}</blockquote>
      <p className="text-12 leading-1.5 text-ink3">{about(shell, ask, person.name)}</p>
    </li>
  );
}

type Past = { at: number; tone: string; words: string; line?: string };

const dots = { plain: "bg-mute", good: "bg-good", warn: "bg-active" } as const;

function sentWords({ t }: Ready, ask: SentAsk): string {
  if (ask.kind === "message") return t("referrals.past.message");
  return t(ask.text === "" ? "referrals.past.bare" : "referrals.past.noted");
}

/** What happened with a person, the oldest first. */
function past(shell: Ready, site: string | null, { job, person }: Row): Past[] {
  const { t } = shell;
  const events: Past[] = [{ at: person.found_at, tone: dots.plain, words: t("referrals.past.found", { company: job.company }), line: t("referrals.past.no_profile") }];
  for (const ask of person.asks) {
    if (ask.sent_at === null) continue;
    const isKnown = ask.state !== "unconfirmed" && ask.settled_at !== null;
    const line = ask.settled_at === null ? t("referrals.step.checking", { site }) : t(isKnown ? "referrals.past.read_back" : "referrals.step.not_confirmed", { site, when: stamp(shell, ask.settled_at) });
    events.push({ at: ask.sent_at, tone: isKnown ? dots.good : dots.warn, words: sentWords(shell, ask), line });
  }
  if (person.accepted_at !== null) events.push({ at: person.accepted_at, tone: dots.good, words: t("referrals.past.accepted"), line: t("referrals.past.from_inbox") });
  for (const { quote, read_at, answer } of person.replies) {
    events.push({ at: read_at, tone: answer === "no" ? dots.plain : dots.good, words: t("referrals.past.replied", { quote }), line: t("referrals.past.their_words") });
  }
  if (job.ended_at !== null) events.push({ at: job.ended_at, tone: dots.plain, words: t("referrals.past.ended") });
  return events.sort((one, other) => one.at - other.at);
}

type Foot = { tone: keyof typeof feet; icon: "check" | "undo" | "clock" | "chat"; name: string; line: string; hasWithdraw?: boolean; next?: SentAsk };

const feet = { good: { box: "bg-goodSoft", ink: "text-goodInk" }, warn: { box: "bg-warnSoft", ink: "text-warnInk" }, acc: { box: "bg-accSoft", ink: "text-accText" } } as const;

/** What the candidate can still do about a person. */
function foot({ t }: Ready, site: string | null, person: ReferralPerson): Foot {
  const next = person.asks.find(({ state }) => state === "queued");
  if (next !== undefined) return { tone: "acc", icon: "clock", name: t("referrals.foot.queued"), line: t("referrals.foot.queued_line"), next };
  if (person.standing === "replied") return { tone: "warn", icon: "chat", name: t("referrals.foot.replied"), line: t("referrals.step.replied") };
  const waits = person.asks.some(({ kind, state }) => kind === "invite" && (state === "sent" || state === "unconfirmed")) && person.accepted_at === null;
  if (waits) return { tone: "warn", icon: "undo", name: t("referrals.foot.pending", { site }), line: t("referrals.foot.pending_line", { site, name: person.name }), hasWithdraw: true };
  return { tone: "good", icon: "check", name: t("referrals.foot.done"), line: t(`referrals.foot.${person.standing === "referred" ? "referred" : "nothing"}`) };
}

function Linked({ words, go }: { words: string; go: () => void }) {
  return (
    <button type="button" onClick={go} className={button}>
      {words}
      <Icon name="external" size={13} />
    </button>
  );
}

function Section({ name, children }: { name: string; children: ReactNode }) {
  return (
    <section aria-label={name} className="flex flex-col gap-[9px]">
      <h3 className={title}>{name}</h3>
      {children}
    </section>
  );
}

/** The exact words that went to 1 person, what happened since, and what the candidate can still do. */
export function AskDialog({ shell, store, account, row, close }: { shell: Ready; store: ReferralsStore; account: PeopleAccount; row: Row; close: () => void }) {
  const { t } = shell;
  const { site, sent_url } = account;
  const { job, person } = row;
  const { tone, icon, name, line, hasWithdraw, next } = foot(shell, site, person);
  const degree = person.degree === 1 || person.degree === 2 || person.degree === 3 ? [t("referrals.degree_long", { degree: t(`referrals.degree.${person.degree}`) })] : [];
  const isOut = person.asks.some(({ sent_at }) => sent_at !== null);
  return (
    <Dialog name={t("referrals.dialog")} close={close} panel="w-full max-w-[680px] rounded-[18px]">
      <header className="flex shrink-0 items-center gap-3 border-b border-line py-4 ps-5 pe-3.5">
        <Avatar company={person.name} size="person" />
        <div className="min-w-0 flex-1 wrap-anywhere">
          <h2 className="text-18 font-extrabold tracking-panel">
            <bdi>{person.name}</bdi>
          </h2>
          <p className="mt-0.5 text-12.5 text-ink3">{[person.headline, job.company, ...degree].filter((part) => part !== "").join(" · ")}</p>
        </div>
        <span className={`inline-flex min-h-7 shrink-0 items-center rounded-full px-[11px] text-12.5 font-bold ${chips[person.standing]}`}>{chipWords(shell, person)}</span>
        <button type="button" onClick={() => store.openLink(person.url)} className="flex min-h-[34px] shrink-0 items-center gap-1.5 rounded-[9px] bg-fill px-3 text-13 font-semibold whitespace-nowrap">
          {t("referrals.open_on", { site })}
          <Icon name="external" size={13} />
        </button>
        <CloseButton words={t("applications.detail.close")} close={close} />
      </header>
      <div className="flex min-h-0 flex-col gap-4 scroll-pane px-5 pt-[18px] pb-5">
        <Section name={t(isOut ? "referrals.words" : "referrals.words_queued")}>
          <ul className="flex flex-col gap-[9px]">
            {person.asks.map((ask) => (
              <Words key={ask.id} shell={shell} ask={ask} person={person} />
            ))}
          </ul>
        </Section>
        <Section name={t("referrals.history")}>
          <ol>
            {past(shell, site, row).map(({ at, tone: dot, words, line: sub }) => (
              <li key={`${at} ${words}`} className="flex gap-2.5 border-t border-line py-[9px]">
                <span className={`mt-[5px] size-[9px] shrink-0 rounded-full ${dot}`} />
                <span className="min-w-0 flex-1">
                  <span className="block text-13 leading-1.4 font-semibold">{words}</span>
                  {sub !== undefined && <span className="mt-0.5 block text-12 leading-1.45 text-ink3">{sub}</span>}
                </span>
                <span className="shrink-0 pt-px text-11.5 whitespace-nowrap text-mute">{stamp(shell, at)}</span>
              </li>
            ))}
          </ol>
        </Section>
        <div className={`flex flex-col gap-[9px] rounded-[14px] px-3.5 py-[13px] ${feet[tone].box}`}>
          <p className={`flex items-center gap-2 text-13.5 font-extrabold ${feet[tone].ink}`}>
            <Icon name={icon} size={16} />
            {name}
          </p>
          <p className="text-12.5 leading-1.55 text-ink2">{line}</p>
          <div className="flex flex-wrap gap-2 empty:hidden">
            {hasWithdraw && sent_url !== null && <Linked words={t("referrals.withdraw", { site })} go={() => store.openLink(sent_url)} />}
            {next && (
              <button type="button" onClick={() => store.stop(next.id)} className={button}>
                {t("referrals.stop")}
              </button>
            )}
            {!person.is_never && person.standing !== "referred" && (
              <button type="button" onClick={() => store.neverAsk(person.contact_id)} className={button}>
                {t("referrals.never_again")}
              </button>
            )}
          </div>
        </div>
      </div>
    </Dialog>
  );
}
