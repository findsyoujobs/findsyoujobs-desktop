import type { ChatMessage } from "../api/types";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import type { ChatsState, ChatsStore } from "./chats";
import type { View } from "./view";

function Said({ children }: { children: string }) {
  return (
    <p dir="auto" className="max-w-(--casey-most) self-start rounded-[18px] rounded-ss-[6px] bg-bubble px-[13px] py-[9px] text-13.5 leading-1.5 break-words whitespace-pre-wrap">
      {children}
    </p>
  );
}

function Message({ t, message: { role, text, error_code } }: { t: Translate; message: ChatMessage }) {
  if (role === "user") {
    return (
      <p dir="auto" className="max-w-(--mine-most) self-end rounded-[18px] rounded-se-[6px] bg-mine px-[13px] py-[9px] text-13.5 leading-1.45 break-words whitespace-pre-wrap text-white">
        {text}
      </p>
    );
  }
  if (role === "tool") return null;
  return <Said>{error_code === null ? text : t(`error.${error_code}`)}</Said>;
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

/** What the user and Casey said, with the newest message in sight. */
export function Messages({ t, store, opened, failed, view }: { t: Translate; store: ChatsStore; view: View } & Pick<ChatsState, "opened" | "failed">) {
  const unopened = (error: unknown, retry: () => void) => <Failure t={t} title={t("casey.unopened")} error={error} again={t("failed.retry")} retry={retry} />;
  switch (opened?.detail.phase) {
    case undefined:
      return failed === undefined ? <Skeleton /> : unopened(failed.error, store.again);
    case "loading":
      return <Skeleton />;
    case "unopened":
      return unopened(opened.detail.error, () => store.select(opened.id));
    case "found": {
      const { messages, card: { job } } = opened.detail.chat;
      const write = (text: string): void => store.write(opened.id, text);
      if (messages.length === 0 && job === null) return <Empty t={t} job={view.job} write={write} />;
      return (
        <>
          {job && (
            <>
              <Said>{t("casey.job_first", { job: t("casey.at", { title: job.title, company: job.company }) })}</Said>
              <Chips chips={[t("casey.chip.plan"), t("casey.chip.pay")]} write={write} />
            </>
          )}
          {messages.map((message) => (
            <Message key={message.id} t={t} message={message} />
          ))}
          <div key={messages.length} ref={toTheEnd} />
        </>
      );
    }
  }
}
