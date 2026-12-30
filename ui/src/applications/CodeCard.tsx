import { useState, useSyncExternalStore } from "react";
import type { CodeWanted } from "../api/types";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { SendingStore } from "./forms";

/** Opens another screen of the app. */
export type Go = (place: "applications" | "live" | "mailbox") => void;

type Props = { shell: Ready; store: SendingStore; company: string; go: Go };

function Reading({ shell: { t, settings }, wanted: { sent_to: email, pressed_at, gives_up_at } }: { shell: Ready; wanted: CodeWanted }) {
  const time = new Intl.DateTimeFormat(settings.language, { timeStyle: "medium" });
  return (
    <div role="status" className="flex shrink-0 items-center gap-2.5 rounded-[11px] bg-accSoft px-3.5 py-2.5 text-accText">
      <Icon name="mail" size={17} />
      <p className="min-w-0 text-[13px] leading-[1.45] wrap-anywhere">
        <strong>{t("code.reading")}</strong> {t("code.sent", { email, time: time.format(pressed_at), until: time.format(gives_up_at) })}
      </p>
    </div>
  );
}

function Card({ shell: { t, settings }, store, company, go, wanted }: Props & { wanted: CodeWanted }) {
  const { failed } = useSyncExternalStore(store.subscribe, store.read);
  const [typed, setTyped] = useState("");
  const code = typed.replace(/\s+/g, "");
  const time = new Intl.DateTimeFormat(settings.language, { timeStyle: "short" });
  return (
    <section aria-labelledby="code-title" className="flex shrink-0 flex-col gap-2.5 rounded-[14px] border border-warnInk bg-warnSoft px-3.5 py-3">
      <h2 id="code-title" className="flex items-center gap-2 text-[14px] font-extrabold text-warnInk">
        <Icon name="mail" size={17} />
        {t("code.title", { company })}
      </h2>
      <div role="status" className="text-[13px] leading-[1.45]">
        {wanted.refused === null ? (
          <p>{t("code.line", { company, email: wanted.sent_to, time: time.format(wanted.pressed_at) })}</p>
        ) : (
          <>
            <p>{t("code.refused")}</p>
            <blockquote dir="auto" className="font-semibold text-bad wrap-anywhere">{wanted.refused}</blockquote>
          </>
        )}
        {wanted.mail_error !== null && <p className="text-ink2">{joined(t("code.none"), t(`error.${wanted.mail_error}`))}</p>}
      </div>
      <form
        className="flex items-center gap-2 rounded-xl bg-panel p-1.5 ps-3.5 shadow-flat"
        onSubmit={(event) => {
          event.preventDefault();
          store.code(code);
        }}
      >
        <input
          aria-label={t("code.type", { company })}
          placeholder={t("code.type", { company })}
          autoComplete="one-time-code"
          spellCheck={false}
          value={typed}
          onChange={({ target }) => setTyped(target.value)}
          className="h-8 min-w-0 flex-1 bg-transparent text-[14px] outline-none"
        />
        <button type="submit" aria-label={t("code.send")} disabled={code.length !== wanted.length} className="grid size-8 shrink-0 place-items-center rounded-full bg-acc text-white disabled:opacity-40">
          <Icon name="up" size={17} />
        </button>
      </form>
      <div className="flex flex-wrap items-center gap-3">
        <p className="min-w-0 flex-[1_1_200px] text-[12px] leading-[1.45] text-ink2">{t("code.meanwhile", { company, time: time.format(wanted.gives_up_at) })}</p>
        {wanted.mailbox === "off" && <button type="button" onClick={() => go("mailbox")} className="min-h-[30px] shrink-0 rounded-[9px] bg-panel px-3 text-[12.5px] font-semibold shadow-flat">{t("code.connect")}</button>}
      </div>
      {failed?.act === "code" && <Failure t={t} title={t("sending.failed.code")} error={failed.error} again={t("failed.retry")} retry={failed.retry} />}
    </section>
  );
}

/** The code that the employer mailed, without which the form does not go out: the app reads it in the mailbox, or asks for it. */
export function CodeCard({ store, ...rest }: Props) {
  const { form } = useSyncExternalStore(store.subscribe, store.read);
  const wanted = form.phase === "shown" ? form.form.code : null;
  if (wanted === null) return null;
  return wanted.mailbox === "reading" ? <Reading shell={rest.shell} wanted={wanted} /> : <Card key={wanted.pressed_at} store={store} wanted={wanted} {...rest} />;
}
