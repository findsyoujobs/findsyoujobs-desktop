import type { ReactNode } from "react";
import type { ActionName } from "../api/client";
import type { Chat } from "../api/types";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { ModelsState } from "../settings/models";
import type { Ready } from "../shell";
import { askedAt, type Block, blocksOf, wasStopped } from "./blocks";
import { ChangeCard } from "./ChangeCard";
import type { ChatsState, ChatsStore } from "./chats";
import { Log } from "./Log";
import { PlanCard } from "./PlanCard";
import type { View } from "./view";

function Said({ children }: { children: string }) {
  return (
    <p dir="auto" className="max-w-(--casey-most) self-start rounded-[18px] rounded-ss-[6px] bg-bubble px-[13px] py-[9px] text-13.5 leading-1.5 break-words whitespace-pre-wrap">
      {children}
    </p>
  );
}

function Asked({ children }: { children: string }) {
  return (
    <p dir="auto" className="max-w-(--mine-most) self-end rounded-[18px] rounded-se-[6px] bg-mine px-[13px] py-[9px] text-13.5 leading-1.45 break-words whitespace-pre-wrap text-white">
      {children}
    </p>
  );
}

function Stopped({ t }: { t: Translate }) {
  return (
    <p className="flex items-center gap-1.5 py-0.5 text-12.5 leading-1.45 font-semibold text-ink3">
      <Icon name="stop" size={14} />
      {t("error.turn_stopped")}
    </p>
  );
}

type TurnProps = { shell: Ready; store: ChatsStore; models: ModelsState; chat: Chat };

/** 1 message of the user's, what Casey did for it, what it said and what it changed. */
function Turn({ shell, store, models, chat: { card, messages }, block: { asked, done } }: TurnProps & { block: Block }) {
  const { t } = shell;
  const steps = done.filter(({ step }) => step !== null);
  const [first, last] = [done[0], done.at(-1)];
  const turn = card.turn?.operation_id;
  const isLive = turn !== undefined && last?.turn_id === turn;
  const from = asked?.created_at ?? first?.created_at ?? 0;
  return (
    <>
      {asked && <Asked>{asked.text}</Asked>}
      {steps.length > 0 && last && <Log shell={shell} steps={steps} took={last.created_at - from} since={isLive ? (askedAt(messages, turn) ?? from) : undefined} isStopped={wasStopped(messages, last)} />}
      {done.map((message) => message.plan && <PlanCard key={message.id} shell={shell} models={models} plan={message.plan} stop={isLive ? () => store.stop(turn) : undefined} isStopped={wasStopped(messages, message)} />)}
      {done.map(({ id, role, text, plan, error_code }) => role === "casey" && plan === null && error_code !== "turn_stopped" && <Said key={id}>{error_code === null ? text : t(`error.${error_code}`)}</Said>)}
      {done.map(({ id, change, step, created_at }) => change && step && <ChangeCard key={id} shell={shell} tool={step.tool} change={change} at={created_at} undo={() => store.undo(card.id, id)} />)}
      {done.map(({ id, error_code }) => error_code === "turn_stopped" && <Stopped key={id} t={t} />)}
    </>
  );
}

/** What Stop does now. It is missing once the turn began to send. */
function Note({ t, chat: { card, messages } }: { t: Translate; chat: Chat }) {
  const sends = messages.some(({ turn_id, step }) => turn_id === card.turn?.operation_id && step?.tool === ("apply.start" satisfies ActionName));
  if (card.turn === null || sends) return null;
  return <p className="max-w-80 self-center text-center text-11.5 leading-1.45 text-mute">{t("casey.ends")}</p>;
}

type ChipsProps = { chips: readonly string[]; write: (text: string) => void };

/** Examples of what to ask. A press puts one in the composer. */
function Chips({ chips, write }: ChipsProps) {
  return (
    <div className="flex flex-wrap gap-1.5">
      {chips.map((chip) => (
        <button
          key={chip}
          type="button"
          onClick={({ currentTarget }) => {
            write(chip);
            currentTarget.closest("dialog")?.querySelector("input")?.focus();
          }}
          className="min-h-7 rounded-full bg-panel px-[11px] text-start text-12.5 font-semibold text-ink2 ring-1 ring-line"
        >
          {chip}
        </button>
      ))}
    </div>
  );
}

function Skeleton() {
  return (
    <div aria-busy="true" className="flex flex-col gap-2.5 pt-1 *:bg-fill">
      <span className="h-[38px] w-[62%] self-end rounded-[18px] rounded-se-[6px]" />
      <span className="h-3.5 w-[40%] rounded-[7px]" />
      <span className="h-16 w-[78%] rounded-[18px] rounded-ss-[6px]" />
      <span className="h-[52px] rounded-[14px]" />
      <span className="h-[38px] w-[48%] self-end rounded-[18px] rounded-se-[6px]" />
    </div>
  );
}

function Empty({ t, job, write }: { t: Translate; job: View["job"] } & Pick<ChipsProps, "write">) {
  const chips = [
    t("casey.chip.find"),
    ...(job?.score === undefined ? [] : [t("casey.chip.why", { company: job.company, score: job.score })]),
    ...(job === undefined ? [] : [t("casey.chip.apply", { company: job.company })]),
    t("casey.chip.cost"),
  ];
  return (
    <>
      <div className="flex flex-col items-center gap-3 px-2.5 pt-[18px] pb-2.5 text-center">
        <Casey width={96} pose="calm" />
        <p className="text-15 font-extrabold">{t("casey.empty")}</p>
        <p className="max-w-[300px] text-13 leading-1.5 text-ink3">{t("casey.anything")}</p>
      </div>
      <div className="w-full max-w-[330px] self-center">
        <Chips chips={chips} write={write} />
      </div>
    </>
  );
}

function toTheEnd(end: HTMLElement | null): void {
  end?.scrollIntoView({ block: "end" });
}

/** What the user and Casey said, with the newest message in sight, and what stops Casey now. */
export function Messages({ shell, store, models, opened, failed, view, alert }: Omit<TurnProps, "chat"> & { view: View; alert: ReactNode } & Pick<ChatsState, "opened" | "failed">) {
  const { t } = shell;
  const unopened = (error: unknown, retry: () => void) => <Failure t={t} title={t("casey.unopened")} error={error} again={t("failed.retry")} retry={retry} />;
  switch (opened?.detail.phase) {
    case undefined:
      return failed === undefined ? <Skeleton /> : unopened(failed.error, store.again);
    case "loading":
      return <Skeleton />;
    case "unopened":
      return unopened(opened.detail.error, () => store.select(opened.id));
    case "found": {
      const { chat } = opened.detail;
      const { card: { job } } = chat;
      const isTold = alert && chat.messages.at(-1)?.error_code === "auth_failed";
      const messages = isTold ? chat.messages.slice(0, -1) : chat.messages;
      const write = (text: string): void => store.write(opened.id, text);
      if (messages.length === 0 && job === null && !alert) return <Empty t={t} job={view.job} write={write} />;
      return (
        <>
          {job && (
            <>
              <Said>{t("casey.job_first", { job: t("casey.at", { title: job.title, company: job.company }) })}</Said>
              <Chips chips={[t("casey.chip.plan"), t("casey.chip.pay")]} write={write} />
            </>
          )}
          {blocksOf(messages).map((block, place) => (
            <Turn key={place} shell={shell} store={store} models={models} chat={chat} block={block} />
          ))}
          <Note t={t} chat={chat} />
          {alert}
          <div key={messages.length} ref={toTheEnd} className="-mt-2" />
        </>
      );
    }
  }
}
