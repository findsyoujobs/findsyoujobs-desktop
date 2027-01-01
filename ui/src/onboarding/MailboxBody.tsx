import type { MailboxStatus } from "../api/types";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { Addressed, ConnectMailbox, Differs, Note } from "../settings/ConnectMailbox";
import { quiet } from "../settings/controls";
import { healthOf, looks, whyUnread } from "../settings/Mailbox";
import type { Kept, MailboxState, MailboxStore } from "../settings/mail";
import type { Ready } from "../shell";

const signUp = "https://accounts.google.com/signup";
const all = { folder: null };

type Props = { shell: Ready; store: MailboxStore; /** The address on the user's resume, where it has one. */ resumeAddress: string | undefined };

/** The provider of a mailbox, or its server where it has no provider that the app knows by name. */
export function providerOf({ provider, host }: MailboxStatus): string | null {
  return provider === "google" ? "Gmail" : host;
}

function Advice({ shell: { t }, store, resumeAddress }: Props) {
  return (
    <>
      <div className="flex flex-wrap items-center gap-2.5 rounded-xl bg-accSoft px-3.5 py-3 text-13 leading-normal text-ink2">
        <span className="text-accText">
          <Icon name="spark" size={16} />
        </span>
        <p className="min-w-0 flex-[1_1_300px]">
          <strong className="font-bold text-ink">{t("onboarding.mailbox.best")}</strong> {t("onboarding.mailbox.best_line")}
        </p>
        <button type="button" onClick={() => store.openLink(signUp)} className="inline-flex min-h-8 items-center gap-[5px] rounded-[9px] bg-panel px-3 text-13 font-semibold text-ink ring-1 ring-line">
          {t("onboarding.mailbox.make")}
          <Icon name="external" size={13} />
        </button>
      </div>
      {resumeAddress && (
        <Note icon="info" look="bg-fill" ink="text-ink3">
          <Addressed words={t("onboarding.mailbox.resume", { address: "\n" })} address={resumeAddress} />
        </Note>
      )}
    </>
  );
}

function Connected({ shell: { t }, store, resumeAddress, kept, mailbox }: Props & { kept: Kept; mailbox: MailboxStatus }) {
  const { address, error_code } = mailbox;
  const health = healthOf(mailbox, kept.status.is_checking);
  return (
    <>
      <div className="flex items-center gap-3 rounded-[14px] bg-listBg px-3.5 py-3 ring-1 ring-line">
        <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-goodSoft text-goodInk">
          <Icon name="mail" size={18} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="text-14 font-bold wrap-anywhere">
            <bdi dir="ltr">{address}</bdi>
          </p>
          <p className="text-12.5 wrap-anywhere text-ink3">
            <bdi dir="ltr">{providerOf(mailbox)}</bdi>
          </p>
        </div>
        <p role="status" className={`shrink-0 rounded-full px-[9px] py-[3px] text-12 font-bold ${looks[health]}`}>
          {t(`mailbox.state.${health}`)}
        </p>
        <button type="button" onClick={store.signOut} className={quiet}>
          {t("mailbox.sign_out")}
        </button>
      </div>
      {error_code !== null && <Failure t={t} title={t("mailbox.not_read")} line={whyUnread(t, mailbox)} error={undefined} />}
      <Differs t={t} address={address} resumeAddress={resumeAddress} />
    </>
  );
}

/** The mailbox of the user's job search, or the ways to connect one. */
export function MailboxBody({ state, ...props }: Props & { state: MailboxState }) {
  const { shell, store, resumeAddress } = props;
  const { t } = shell;
  if (state.phase === "loading") return <div aria-busy="true" className="h-[180px] rounded-xl bg-fill" />;
  if (state.phase === "unopened") return <Failure t={t} title={t("mailbox.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  const { mailbox } = state.status;
  return (
    <>
      <p className="text-14 leading-1.55 text-ink2">{t("onboarding.mailbox.line")}</p>
      {mailbox ? (
        <Connected {...props} kept={state} mailbox={mailbox} />
      ) : (
        <ConnectMailbox shell={shell} store={store} kept={state} reads={all} resumeAddress={resumeAddress} advice={<Advice {...props} />} />
      )}
    </>
  );
}
