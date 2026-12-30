import type { ChatMessage } from "../api/types";
import { Casey } from "../Casey";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import type { ChatsState, ChatsStore } from "./chats";

function Message({ t, message: { role, text, error_code } }: { t: Translate; message: ChatMessage }) {
  if (role === "user") {
    return (
      <p dir="auto" className="max-w-[316px] self-end rounded-[18px] rounded-se-[6px] bg-mine px-[13px] py-[9px] text-13.5 leading-1.45 break-words whitespace-pre-wrap text-white">
        {text}
      </p>
    );
  }
  if (role === "tool") return null;
  return (
    <p dir="auto" className="max-w-[326px] self-start rounded-[18px] rounded-ss-[6px] bg-bubble px-[13px] py-[9px] text-13.5 leading-1.5 break-words whitespace-pre-wrap">
      {error_code === null ? text : t(`error.${error_code}`)}
    </p>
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

function Empty({ t }: { t: Translate }) {
  return (
    <div className="flex flex-col items-center gap-3 px-2.5 pt-[18px] pb-2.5 text-center">
      <Casey width={96} pose="calm" />
      <p className="text-15 font-extrabold">{t("casey.empty")}</p>
      <p className="max-w-[300px] text-13 leading-1.5 text-ink3">{t("casey.anything")}</p>
    </div>
  );
}

function toTheEnd(end: HTMLElement | null): void {
  end?.scrollIntoView({ block: "end" });
}

/** What the user and Casey said, with the newest message in sight. */
export function Messages({ t, store, opened, failed }: { t: Translate; store: ChatsStore } & Pick<ChatsState, "opened" | "failed">) {
  const unopened = (error: unknown, retry: () => void) => <Failure t={t} title={t("casey.unopened")} error={error} again={t("failed.retry")} retry={retry} />;
  switch (opened?.detail.phase) {
    case undefined:
      return failed === undefined ? <Skeleton /> : unopened(failed.error, store.start);
    case "loading":
      return <Skeleton />;
    case "unopened":
      return unopened(opened.detail.error, () => store.select(opened.id));
    case "found": {
      const { messages } = opened.detail.chat;
      if (messages.length === 0) return <Empty t={t} />;
      return (
        <>
          <div className="mt-auto" />
          {messages.map((message) => (
            <Message key={message.id} t={t} message={message} />
          ))}
          <div key={messages.length} ref={toTheEnd} />
        </>
      );
    }
  }
}
