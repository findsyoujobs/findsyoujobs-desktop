import { type ReactNode, useId, useState } from "react";
import type { Input } from "../api/client";
import { errorCodes, type SignInAt } from "../api/types";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { intoView, quiet } from "./controls";
import type { Kept, MailboxStore } from "./mail";

type Props = {
  shell: Ready;
  store: MailboxStore;
  kept: Kept;
  /** What the app may read from the start. Without it, the user picks that once the mailbox is connected. */
  reads?: Input<"mail.connect">["reads"];
  /** The address on the user's resume. */
  resumeAddress?: string | undefined;
  /** What the user should know before they pick a way. */
  advice?: ReactNode;
};
/** Signs in at `provider`, whose page offers the account `hint` first. */
type SignIn = (provider: SignInAt, hint?: string) => void;

export const names: Readonly<Record<SignInAt, string>> = { google: "Google", microsoft: "Microsoft" };
const way = "inline-flex min-h-10 items-center gap-2 rounded-[10px] px-4 text-14";
const first = `${way} bg-acc font-bold text-white`;
const second = `${way} bg-panel font-semibold ring-1 ring-line`;
const label = "flex min-w-0 flex-col gap-[5px] text-12.5 font-semibold text-ink2";
const field = "h-[38px] w-full min-w-0 rounded-[10px] bg-fill px-3 text-13.5 font-medium text-ink";
const go = "min-h-[38px] shrink-0 rounded-[10px] bg-acc px-4 text-13.5 font-bold text-white disabled:opacity-50";

function domainOf(address: string): string {
  return address.trim().toLowerCase().split("@")[1] ?? "";
}

/** The provider whose own page signs in the user of `address`. */
function providerOf(address: string): SignInAt | undefined {
  const domain = domainOf(address);
  if (domain === "gmail.com" || domain === "googlemail.com") return "google";
  return /^(outlook|hotmail|live|msn)\.[a-z.]+$/.test(domain) ? "microsoft" : undefined;
}

/** The page that says how to make an app password for `address`. */
function helpFor(address: string): string {
  const domain = domainOf(address);
  if (providerOf(address) === "google") return "https://support.google.com/accounts/answer/185833";
  if (domain === "fastmail.com") return "https://www.fastmail.help/hc/en-us/articles/360058752854";
  return `https://www.google.com/search?q=${encodeURIComponent(`${domain} IMAP app password`.trim())}`;
}

/** What the user's browser shows once the sign-in ended. The core picks the words of a failure by its code. */
export function goodbye(t: Translate): Input<"mail.sign_in">["goodbye"] {
  return {
    connected: t("mailbox.connected"),
    failed: t("mailbox.form.unconnected"),
    reasons: errorCodes.map((code) => ({ code, words: t(`error.${code}`) })),
    back: t("mailbox.goodbye"),
  };
}

function Note({ icon, look, ink, children }: { icon: "info" | "spark"; look: string; ink: string; children: ReactNode }) {
  return (
    <div className={`flex gap-2.5 rounded-xl px-3.5 py-3 text-13 leading-normal text-ink2 ${look}`}>
      <span className={`pt-px ${ink}`}>
        <Icon name={icon} size={16} />
      </span>
      {children}
    </div>
  );
}

/** A sentence with `address` in bold, at the line break that `words` has in its place. */
export function Addressed({ words, address }: { words: string; address: string }) {
  const [before, after] = words.split("\n");
  return (
    <p className="min-w-0 wrap-anywhere">
      {before}
      <bdi dir="ltr" className="font-bold text-ink">
        {address}
      </bdi>
      {after}
    </p>
  );
}

/** Says so when the user's mailbox is not the one on their resume. It waits until they typed the whole address. */
export function Differs({ t, address, resumeAddress }: { t: Translate; address: string; resumeAddress: string | undefined }) {
  const used = address.trim().toLowerCase();
  if (!resumeAddress || !/^[^@\s]+@[^@\s]+\.[^@\s]{2,}$/.test(used) || used === resumeAddress.toLowerCase()) return null;
  const line = providerOf(resumeAddress) === "google" ? "mailbox.differs_gmail" : "mailbox.differs";
  return (
    <Note icon="info" look="bg-warnSoft" ink="text-warnInk">
      <Addressed words={t(line, { address: "\n" })} address={resumeAddress} />
    </Note>
  );
}

function Waiting({ shell: { t }, store, provider }: Props & { provider: string }) {
  return (
    <div className="flex items-center gap-3 rounded-[14px] bg-listBg p-3.5 ring-1 ring-line">
      <span className="text-mute">
        <Icon name="clock" size={18} />
      </span>
      <div className="min-w-0 flex-1">
        <h3 ref={(title) => title?.focus()} tabIndex={-1} className="text-14 font-bold outline-none">
          {t("mailbox.waiting", { provider })}
        </h3>
        <p className="mt-0.5 text-13 leading-normal text-ink2">{t("mailbox.waiting_line", { provider })}</p>
      </div>
      <button type="button" onClick={store.cancelSignIn} className={quiet}>
        {t("resume.cancel")}
      </button>
    </div>
  );
}

/** The server and the app password of a mailbox whose provider has no page that signs the user in. */
function ByPassword({ shell: { t }, store, kept: { status, form }, address }: Props & { address: string }) {
  const id = useId();
  const isConnecting = form?.phase === "connecting";
  const at = providerOf(address);
  const known = status.mailbox !== null && providerOf(status.mailbox.address) === at ? status.mailbox : undefined;
  const host = known?.host ?? (at === "google" ? "imap.gmail.com" : undefined);
  return (
    <>
      <label className={label}>
        {t("mailbox.form.host")}
        <input name="host" required autoComplete="off" readOnly={isConnecting} defaultValue={host} dir="ltr" className={field} />
      </label>
      <label className={label}>
        {t("mailbox.form.port")}
        <input name="port" type="number" required min={1} max={65535} readOnly={isConnecting} defaultValue={known?.port ?? 993} dir="ltr" className={field} />
      </label>
      <div className={`${label} col-span-3`}>
        <label htmlFor={id}>{t("mailbox.form.password")}</label>
        <div className="flex gap-2">
          <input id={id} name="password" type="password" required autoComplete="off" readOnly={isConnecting} aria-describedby={`${id}-note`} dir="ltr" className={field} />
          <button type="submit" disabled={isConnecting} className={go}>
            {t(isConnecting ? "mailbox.form.connecting" : "mailbox.form.connect")}
          </button>
        </div>
        <p className="flex flex-wrap items-center gap-x-1 text-12 leading-1.45 font-medium text-ink3">
          <span id={`${id}-note`}>{t("mailbox.form.password_note")}</span>
          <button type="button" onClick={() => store.openLink(helpFor(address))} className="min-h-6 font-medium text-accText underline">
            {t("mailbox.form.how")}
          </button>
        </p>
      </div>
    </>
  );
}

/** A mailbox by its address. Where that is at a provider with a sign-in of its own, the app offers that first. */
function Other(props: Props & { address: string; type: (address: string) => void; signIn: SignIn; back: () => void }) {
  const { shell, store, kept, reads, address, type, signIn, back } = props;
  const { t } = shell;
  const { mailbox } = kept.status;
  const [turnedDown, turnDown] = useState(mailbox?.provider === "imap" ? providerOf(mailbox.address) : undefined);
  const at = providerOf(address);
  const provider = at === turnedDown ? undefined : at;
  const isConnecting = kept.form?.phase === "connecting";
  return (
    <form
      aria-labelledby="other"
      className="flex flex-col gap-3 rounded-[14px] bg-listBg p-3.5 ring-1 ring-line"
      onSubmit={(event) => {
        event.preventDefault();
        if (provider !== undefined) {
          signIn(provider, address.trim());
          return;
        }
        const typed = new FormData(event.currentTarget);
        store.connect({ address, host: String(typed.get("host")), port: Number(typed.get("port")), password: String(typed.get("password")), reads });
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-x-3">
        <h3 id="other" className="text-14 font-bold">
          {t("mailbox.form.title")}
        </h3>
        <button type="button" disabled={isConnecting} onClick={back} className="min-h-6 text-13 font-semibold text-ink2">
          {t("mailbox.instead")}
        </button>
      </div>
      <div className="grid grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)_80px] gap-x-2.5 gap-y-3">
        <label className={label}>
          {t("mailbox.form.address")}
          <input type="email" required autoComplete="off" readOnly={isConnecting} value={address} onChange={({ target }) => type(target.value)} dir="ltr" className={field} />
        </label>
        {provider === undefined && <ByPassword key={at} {...props} />}
      </div>
      {provider !== undefined && (
        <>
          <p className="text-13 leading-normal text-ink2">{t("mailbox.at", { provider: names[provider] })}</p>
          <div className="flex flex-wrap gap-2">
            <button type="submit" className={go}>
              {t("mailbox.sign_in", { provider: names[provider] })}
            </button>
            <button type="button" onClick={() => turnDown(provider)} className="min-h-[38px] px-2 text-13 font-semibold text-ink2">
              {t("mailbox.by_password")}
            </button>
          </div>
        </>
      )}
    </form>
  );
}

/** The ways to connect a mailbox. The user's press on one lets the app read it. */
export function ConnectMailbox(props: Props) {
  const { shell, store, kept, reads, resumeAddress, advice } = props;
  const { t } = shell;
  const { form, status } = kept;
  const isAgain = status.mailbox !== null;
  const [isOther, setIsOther] = useState(status.mailbox?.provider === "imap");
  const [address, setAddress] = useState(status.mailbox?.address ?? "");
  const signIn: SignIn = (provider, hint) => store.signIn({ provider, address: hint, reads, goodbye: goodbye(t) });

  function back(): void {
    store.reconnect(isAgain);
    setIsOther(false);
  }

  if (form?.phase === "waiting") return <Waiting {...props} provider={names[form.at]} />;
  return (
    <>
      {form?.error !== undefined && (
        <div ref={intoView}>
          <Failure t={t} title={t("mailbox.form.unconnected")} error={form.error} />
        </div>
      )}
      {isOther ? (
        <>
          <Other {...props} address={address} type={setAddress} signIn={signIn} back={back} />
          <Differs t={t} address={address} resumeAddress={resumeAddress} />
        </>
      ) : (
        <>
          {advice}
          <div className="flex flex-wrap gap-2">
            <button type="button" onClick={() => signIn("google")} className={first}>
              <Icon name="mail" size={16} />
              {t("mailbox.sign_in", { provider: names.google })}
            </button>
            <button type="button" onClick={() => signIn("microsoft")} className={second}>
              <Icon name="mail" size={16} />
              {t("mailbox.sign_in", { provider: names.microsoft })}
            </button>
            <button type="button" onClick={() => setIsOther(true)} className={second}>
              {t("mailbox.other")}
            </button>
          </div>
        </>
      )}
      {isAgain && (
        <button type="button" disabled={form?.phase === "connecting"} onClick={() => store.reconnect(false)} className={`${quiet} self-start`}>
          {t("resume.cancel")}
        </button>
      )}
    </>
  );
}
