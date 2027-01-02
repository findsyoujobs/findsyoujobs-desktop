import { useSyncExternalStore } from "react";
import type { ApplicationCard, MailboxStatus, MailSignal } from "../api/types";
import type { ApplicationsStore } from "../applications/tracker";
import { count, moment } from "../discover/words";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { joined } from "../usage/holds";
import { Card, Group, Row } from "./Card";
import { ConnectMailbox, goodbye, names } from "./ConnectMailbox";
import { foot, quiet, rowLine, rowName, rowNote, strong } from "./controls";
import { eachCost } from "./cost";
import type { Folders, Kept, MailboxStore } from "./mail";
import type { ModelsStore } from "./models";

const consent = ["reads", "keeps", "leaves", "which"] as const;

type Props = { shell: Ready; store: MailboxStore };
type KeptProps = Props & { kept: Kept };
type Health = "working" | "checking" | "unpicked" | "failed";
export const looks: Readonly<Record<Health, string>> = {
  working: "bg-goodSoft text-goodInk",
  checking: "bg-accSoft text-accText",
  unpicked: "bg-warnSoft text-warnInk",
  failed: "bg-badSoft text-bad",
};

/** What the app does with a mailbox. The press that connects one agrees to it, and so does the button that turns the reading on again. */
function Consent({ shell: { t }, store, isOff }: Props & { isOff: boolean }) {
  return (
    <Group id="consent" title={t("mailbox.consent.title")}>
      <Card>
        <dl>
          {consent.map((part) => (
            <div key={part} className="border-t border-line px-[15px] py-3 first:border-t-0">
              <dt className={rowName}>{t(`mailbox.consent.${part}`)}</dt>
              <dd className={`mt-0.5 ${rowLine}`}>{t(`mailbox.consent.${part}_text`)}</dd>
            </div>
          ))}
        </dl>
      </Card>
      {isOff && (
        <button type="button" onClick={store.enable} className={`${strong} self-start`}>
          {t("mailbox.turn_on")}
        </button>
      )}
    </Group>
  );
}

export function healthOf({ error_code, reads }: MailboxStatus, isChecking: boolean): Health {
  if (isChecking) return "checking";
  if (error_code !== null) return "failed";
  return reads === null ? "unpicked" : "working";
}

/** Why the last check of `mailbox` failed. */
export function whyUnread(t: Translate, { provider, error_code }: MailboxStatus): string {
  if (provider !== "imap" && error_code === "mail_refused") return t("mailbox.signed_out", { provider: names[provider] });
  return t(`error.${error_code ?? "unexpected"}`);
}

function Account({ shell, store, kept: { status }, mailbox }: KeptProps & { mailbox: MailboxStatus }) {
  const { t, settings } = shell;
  const { provider, address, read_at, error_code, reads } = mailbox;
  const isRefused = error_code === "mail_refused";
  const health = healthOf(mailbox, status.is_checking);
  return (
    <>
      <Row title={address} icon="mail" accent line={read_at === null ? t("mailbox.never_read") : t("mailbox.last_read", { time: moment(settings.language, read_at) })}>
        <p role="status" className={`rounded-full px-[9px] py-[3px] text-11.5 font-bold ${looks[health]}`}>
          {t(`mailbox.state.${health}`)}
        </p>
        <button type="button" disabled={status.is_checking || reads === null || isRefused} onClick={store.checkNow} className={quiet}>
          {t("mailbox.check_now")}
        </button>
        {provider === "imap" && (
          <button type="button" onClick={() => store.reconnect(true)} className={isRefused ? strong : quiet}>
            {t("mailbox.reconnect")}
          </button>
        )}
        {provider !== "imap" && isRefused && (
          <button type="button" onClick={() => store.signIn({ provider, address, goodbye: goodbye(t) })} className={strong}>
            {t("mailbox.sign_in", { provider: names[provider] })}
          </button>
        )}
      </Row>
      {error_code !== null && (
        <div role="alert" className={`border-t border-line px-[15px] py-3 text-ink2 ${rowNote}`}>
          <p className="font-bold text-bad">{t("mailbox.not_read")}</p>
          <p>{whyUnread(t, mailbox)}</p>
          <p className="mt-1 font-mono text-11.5 text-ink2">
            <span dir="ltr">{error_code}</span>
          </p>
        </div>
      )}
      <Row title={t("mailbox.sign_out")} line={t("mailbox.sign_out_line")}>
        <button type="button" onClick={store.signOut} className={quiet}>
          {t("mailbox.sign_out")}
        </button>
      </Row>
    </>
  );
}

function FolderPicker({ shell: { t }, store, folders, picked }: Props & { folders: Folders; picked: MailboxStatus["reads"] }) {
  if (folders.phase === "loading") return <div aria-busy="true" className="h-[34px] rounded-[9px] bg-fill" />;
  if (folders.phase === "unlisted") {
    return <Failure t={t} title={t("mailbox.unlisted")} error={folders.error} again={t("failed.retry")} retry={store.listFolders} />;
  }
  const folder = picked?.folder ?? null;
  const isGone = folder !== null && folders.folders.every(({ name }) => name !== folder);
  return (
    <Select name={t("mailbox.folder")} value={folder ?? ""} pick={(name) => store.set({ reads: { folder: name } })}>
      {folder === null && (
        <option value="" disabled>
          {t("mailbox.pick")}
        </option>
      )}
      {isGone && <option value={folder}>{picked?.label}</option>}
      {folders.folders.map(({ name, label }) => (
        <option key={name} value={name}>
          {label}
        </option>
      ))}
    </Select>
  );
}

function Reads({ shell, store, kept: { folders }, reads }: KeptProps & { reads: MailboxStatus["reads"] }) {
  const { t } = shell;
  const isOne = folders !== undefined || typeof reads?.folder === "string";
  const choices = [
    { words: t("mailbox.all"), isOn: !isOne && reads !== null, pick: () => store.set({ reads: { folder: null } }) },
    { words: t("mailbox.one_folder"), isOn: isOne, pick: store.listFolders },
  ];
  return (
    <fieldset aria-describedby="reads_line" className="flex flex-col gap-2 px-[15px] py-3">
      <legend className={`float-start ${rowName}`}>{t("mailbox.reads")}</legend>
      <p id="reads_line" className={`clear-both ${rowLine}`}>
        {t("mailbox.reads_line")}
      </p>
      {choices.map(({ words, isOn, pick }) => (
        <label key={words} className="flex min-h-[26px] items-center gap-2 text-13 font-semibold">
          <input type="radio" name="reads" checked={isOn} onChange={pick} className="size-4 accent-acc" />
          {words}
        </label>
      ))}
      {folders && <FolderPicker shell={shell} store={store} folders={folders} picked={reads} />}
    </fieldset>
  );
}

function KeptMail({ shell: { t, settings }, store, mail, cards }: Props & { mail: MailSignal; cards: readonly ApplicationCard[] }) {
  const { id, kind, sender, sender_name, subject, received_at, beside, moved_to, gave_up_by } = mail;
  const isLoose = beside.length !== 1 && moved_to === null;
  return (
    <li className={`flex flex-col gap-1 border-t border-line px-[15px] py-3 first:border-t-0 ${rowLine}`}>
      <p className="text-13.5 font-semibold wrap-anywhere text-ink">
        <bdi>{subject}</bdi>
      </p>
      <p className="wrap-anywhere">{[t(`applications.mail.kind.${kind}`), moment(settings.language, received_at), sender_name || sender].join(" · ")}</p>
      {beside.map(({ id: one, title, company }) => (
        <p key={one} className="wrap-anywhere">
          {[title, company].join(" · ")}
        </p>
      ))}
      {beside.length === 0 && <p className="text-warnInk">{t("mailbox.fits_none")}</p>}
      {beside.length > 1 && <p className="text-warnInk">{t("applications.mail.many")}</p>}
      {gave_up_by !== null && <p className="text-warnInk">{joined(t(`error.${gave_up_by}`), t("applications.mail.gave_up"))}</p>}
      {isLoose && cards.length > 0 && (
        <div className="max-w-[320px] pt-1">
          <Select name={t("mailbox.attach_name", { subject })} value="" pick={(application_id) => store.attach({ mail_id: id, application_id })}>
            <option value="" disabled>
              {t("mailbox.attach")}
            </option>
            {cards.map((card) => (
              <option key={card.id} value={card.id}>
                {[card.title, card.company].join(" · ")}
              </option>
            ))}
          </Select>
        </div>
      )}
    </li>
  );
}

function KeptMails({ shell, store, kept: { kept }, applications }: KeptProps & { applications: ApplicationsStore }) {
  const { t, settings } = shell;
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { signals, total } = kept;
  return (
    <Group id="kept" title={t("mailbox.kept")}>
      {signals.length === 0 && <p className={foot}>{t("mailbox.kept_none")}</p>}
      {signals.length > 0 && (
        <Card>
          <ul aria-labelledby="kept">
            {signals.map((mail) => (
              <KeptMail key={mail.id} shell={shell} store={store} mail={mail} cards={list.phase === "listed" ? list.cards : []} />
            ))}
          </ul>
        </Card>
      )}
      {total > signals.length && (
        <p className={foot}>{t("mailbox.kept_some", { shown: count(settings.language, signals.length), total: count(settings.language, total) })}</p>
      )}
    </Group>
  );
}

function Connected({ shell, store, models, kept }: KeptProps & { models: ModelsStore }) {
  const { t } = shell;
  const cost = eachCost(shell, useSyncExternalStore(models.subscribe, models.read), "mail");
  const { mailbox, uses_model } = kept.status;
  if (mailbox === null || kept.form !== undefined) {
    return (
      <Group id="connect" title={t("mailbox.yours")}>
        <ConnectMailbox shell={shell} store={store} kept={kept} />
      </Group>
    );
  }
  return (
    <>
      <Group id="yours" title={t("mailbox.yours")}>
        <Card>
          <Account shell={shell} store={store} kept={kept} mailbox={mailbox} />
        </Card>
      </Group>
      <Group id="scope" title={t("mailbox.reads")}>
        <Card>
          <Reads shell={shell} store={store} kept={kept} reads={mailbox.reads} />
          <label className="block border-t border-line">
            <Row title={t("mailbox.uses_model")} line={joined(t("mailbox.uses_model_line"), cost)}>
              <Switch on={uses_model} turn={(on) => store.set({ uses_model: on })} />
            </Row>
          </label>
        </Card>
        <p className={foot}>{t("mailbox.foot")}</p>
      </Group>
    </>
  );
}

function TurnOff({ shell: { t }, store }: Props) {
  return (
    <Card>
      <Row title={t("mailbox.turn_off")} line={t("mailbox.turn_off_line")}>
        <button type="button" onClick={store.disable} className={quiet}>
          {t("mailbox.turn_off")}
        </button>
      </Row>
    </Card>
  );
}

/** The mailbox of the user's job search: what the app may read in it, and what it kept. */
export function Mailbox({ shell, store, models, applications }: Props & { models: ModelsStore; applications: ApplicationsStore }) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") {
    return <Failure t={t} title={t("mailbox.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  }
  const { is_on, mailbox } = state.status;
  return (
    <>
      <p className="text-13 leading-1.45 text-ink3">{t("mailbox.line")}</p>
      {state.failed && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
      {!(is_on && mailbox) && <Consent shell={shell} store={store} isOff={mailbox !== null} />}
      {(is_on || mailbox === null) && <Connected shell={shell} store={store} models={models} kept={state} />}
      {is_on && mailbox && <TurnOff shell={shell} store={store} />}
      {(mailbox !== null || state.kept.total > 0) && <KeptMails shell={shell} store={store} kept={state} applications={applications} />}
    </>
  );
}
