import { expect } from "vitest";
import type { Input } from "../api/client";
import { type ErrorCode, errorCodes, type MailboxStatus, type MailFolder, type MailSignal, type MailStatus } from "../api/types";

/** What the app gives the user's browser to show in English, whichever way a sign-in ends. */
export const goodbye = {
  connected: "Your mailbox is connected",
  failed: "The mailbox did not connect",
  reasons: errorCodes.map((code) => ({ code, words: expect.any(String) })),
  back: "You can close this tab and go back to Finds you jobs.",
};

/** A rejection at 9:40 UTC on Dec 9 2026, which the app ties to no application. */
export function mail(more: Partial<MailSignal> = {}): MailSignal {
  return {
    id: "mail-1",
    sender: "no-reply@greenhouse.example",
    sender_name: "Tideline",
    subject: "Your application to Tideline",
    received_at: Date.UTC(2026, 11, 9, 9, 40),
    kind: "rejection",
    sorted_by: "rule",
    gave_up_by: null,
    code: null,
    link: null,
    due_on: null,
    moved_to: null,
    beside: [],
    ...more,
  };
}

/** The core's mailbox as the app sees it: what each change leaves behind. */
export function fakeMail() {
  let status: MailStatus = { is_on: false, agreed_at: null, uses_model: false, mailbox: null, is_checking: false };
  let signals: MailSignal[] = [];
  let folders: readonly MailFolder[] = [
    { name: "INBOX", label: "INBOX" },
    { name: "Jobs &ANw-", label: "Jobs Ü" },
  ];

  function change(next: Partial<MailboxStatus>): void {
    if (status.mailbox) status = { ...status, mailbox: { ...status.mailbox, ...next } };
  }

  function connect(mailbox: Pick<MailboxStatus, "provider" | "address" | "host" | "port">, picked: Input<"mail.connect">["reads"]): void {
    const before = status.mailbox?.address === mailbox.address ? status.mailbox.reads : null;
    status = { ...status, mailbox: { ...mailbox, reads: picked ? { folder: null, label: null } : before, read_at: null, error_code: null } };
  }

  /** The user says yes on Google's page, with the account the app named or their own. */
  function signIn({ provider, address, reads }: Input<"mail.sign_in">): void {
    if (provider === "microsoft") throw { code: "mail_unregistered", detail: "the app has no reader for Microsoft yet" };
    connect({ provider, address: address ?? "asha.jobs@gmail.com", host: null, port: null }, reads);
  }

  function set({ reads, uses_model }: Input<"mail.settings.set">): void {
    if (typeof uses_model === "boolean") status = { ...status, uses_model };
    if (!reads) return;
    const folder = reads.folder ?? null;
    change({ reads: { folder, label: folders.find(({ name }) => name === folder)?.label ?? folder } });
  }

  function attach({ mail_id }: Input<"mail.attach">): MailSignal {
    const found = signals.find(({ id }) => id === mail_id);
    if (!found) throw new Error(`the fake core has no mail ${mail_id}`);
    const attached: MailSignal = { ...found, moved_to: "rejected", beside: [{ id: "Backend Engineer", title: "Backend Engineer", company: "Tideline" }] };
    signals = signals.map((one) => (one === found ? attached : one));
    return attached;
  }

  return {
    /** Mail is on, and 1 mailbox is connected. */
    connected(mailbox: Partial<MailboxStatus> = {}, kept: MailSignal[] = []): void {
      const whole: MailboxStatus = { provider: "imap", address: "asha@example.com", host: "imap.example.com", port: 993, reads: { folder: null, label: null }, read_at: null, error_code: null };
      status = { ...status, is_on: true, agreed_at: 0, mailbox: { ...whole, ...mailbox } };
      signals = kept;
    },
    /** The folders that the mailbox has from now on. */
    has(now: readonly MailFolder[]): void {
      folders = now;
    },
    /** Ends a check, and gives the event the core sends for it. */
    end(how: MailSignal[] | ErrorCode) {
      const failed = typeof how === "string";
      status = { ...status, is_checking: false };
      change(failed ? { error_code: how } : { error_code: null, read_at: Date.UTC(2026, 11, 9, 11, 14) });
      if (!failed) signals = how;
      return {
        type: "operation.changed",
        id: "check-1",
        kind: "mail_check",
        state: failed ? ("failed" as const) : ("succeeded" as const),
        error_code: failed ? how : null,
        progress: null,
        progress_note: null,
      };
    },
    run(name: string, input: unknown): unknown {
      switch (name) {
        case "mail.enable":
          status = { ...status, is_on: true, agreed_at: 0 };
          return status;
        case "mail.disable":
          status = { ...status, is_on: false, is_checking: false };
          return status;
        case "mail.connect": {
          const { address, host, port, reads } = input as Input<"mail.connect">;
          connect({ provider: "imap", address, host, port }, reads);
          return status;
        }
        case "mail.sign_in":
          signIn(input as Input<"mail.sign_in">);
          return status;
        case "mail.cancel_sign_in":
          return status;
        case "mail.disconnect":
          status = { ...status, mailbox: null };
          signals = [];
          return status;
        case "mail.settings.set":
          set(input as Input<"mail.settings.set">);
          return status;
        case "mail.check_now":
          status = { ...status, is_checking: true };
          return status;
        case "mail.status":
          return status;
        case "mail.folders":
          return { folders };
        case "mail.signals":
          return { total: signals.length, signals };
        case "mail.attach":
          return attach(input as Input<"mail.attach">);
        default:
          return undefined;
      }
    },
  };
}
