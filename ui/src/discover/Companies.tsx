import { type FormEvent, useState } from "react";
import { CoreError } from "../api/client";
import type { FollowedSource } from "../api/types";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { DiscoverStore } from "./store";
import { Avatar } from "../Avatar";
import { boardName, boards, count, moment } from "./words";

type Props = { shell: Ready; store: DiscoverStore; sources: readonly FollowedSource[]; close: () => void };
/** How the last thing the user asked here went. */
type Said = { line: string } | { error: unknown; isStop: boolean } | undefined;

const bare = (url: string): string => url.replace("https://", "");

function Follow({ shell: { t, settings }, store, say }: Pick<Props, "shell" | "store"> & { say: (said: Said) => void }) {
  const [typed, setTyped] = useState("");
  const [waiting, setWaiting] = useState(false);
  const kinds = new Intl.ListFormat(settings.language).format(Object.values(boards));

  async function follow(event: FormEvent): Promise<void> {
    event.preventDefault();
    setWaiting(true);
    say(undefined);
    try {
      const { company, url, was_followed } = await store.follow(typed.trim());
      say({ line: t(was_followed ? "discover.follow.already" : "discover.follow.now", { company: company ?? bare(url) }) });
      setTyped("");
    } catch (error: unknown) {
      reportError(error);
      say({ error, isStop: false });
    }
    setWaiting(false);
  }

  return (
    <form onSubmit={(event) => void follow(event)} className="flex flex-col gap-3">
      <div className="flex flex-col gap-1.5">
        <label htmlFor="board" className="text-[12.5px] font-semibold text-ink2">
          {t("discover.follow.link")}
        </label>
        <div className="flex gap-2">
          <input
            id="board"
            autoFocus
            dir="auto"
            spellCheck={false}
            value={typed}
            onChange={({ target }) => setTyped(target.value)}
            className="h-[38px] min-w-0 flex-1 rounded-[10px] bg-fill px-3 text-[13.5px] font-medium text-ink placeholder:text-ink3"
          />
          <button
            type="submit"
            disabled={waiting || typed.trim() === ""}
            className="min-h-[38px] shrink-0 rounded-[10px] bg-acc px-4 text-[13.5px] font-bold text-white disabled:opacity-50"
          >
            {t("discover.follow.add")}
          </button>
        </div>
        <p className="text-[12px] text-ink3">{t("discover.follow.kinds", { boards: kinds })}</p>
      </div>
    </form>
  );
}

function Company({ shell: { t, settings }, source, stop }: Pick<Props, "shell"> & { source: FollowedSource; stop: (name: string, url: string) => void }) {
  const { url, last_read } = source;
  const name = source.company ?? bare(url);
  const failure = last_read?.failure ?? null;
  return (
    <li className="flex items-center gap-3 py-2.5">
      <Avatar company={name} size="detail" />
      <div className="min-w-0 flex-1">
        <p dir="auto" className="truncate text-[14px] font-semibold">{name}</p>
        <p className="text-[12px] text-ink3">
          {[
            boardName(source.source),
            last_read === null
              ? t("discover.follow.unread")
              : t("discover.follow.read", { number: count(settings.language, last_read.jobs), when: moment(settings.language, last_read.at) }),
          ].join(" · ")}
        </p>
        {last_read !== null && last_read.not_wanted > 0 && (
          <p className="text-[12px] text-ink3">{t("discover.follow.left_out", { number: count(settings.language, last_read.not_wanted) })}</p>
        )}
        {failure !== null && <p className="text-[12px] text-bad">{t(`error.${failure}`)}</p>}
      </div>
      <button
        type="button"
        aria-label={t("discover.follow.stop_company", { company: name })}
        onClick={() => stop(name, url)}
        className="min-h-[34px] shrink-0 rounded-[9px] bg-fill px-3 text-[13px] font-semibold"
      >
        {t("discover.follow.stop")}
      </button>
    </li>
  );
}

function Refused({ shell: { t }, error, isStop }: Pick<Props, "shell"> & { error: unknown; isStop: boolean }) {
  if (error instanceof CoreError && error.code === "board_unknown") {
    return <p role="alert" className="text-[13px] text-bad">{t("error.board_unknown")}</p>;
  }
  return <Failure t={t} title={t(isStop ? "discover.failed.unfollow" : "discover.follow.failed")} error={error} />;
}

/** The job boards the user follows: what the last scan got from each, and the field that adds 1. */
export function Companies({ shell, store, sources, close }: Props) {
  const { t } = shell;
  const [said, say] = useState<Said>();

  async function stop(company: string, url: string): Promise<void> {
    try {
      await store.unfollow(url);
      say({ line: t("discover.follow.stopped", { company }) });
    } catch (error: unknown) {
      reportError(error);
      say({ error, isStop: true });
    }
  }

  return (
    <Dialog name={t("discover.companies")} close={close} panel="w-full max-w-[620px] rounded-[18px]">
      <div className="flex min-h-0 flex-col gap-4 p-6">
        <div className="flex items-center justify-between gap-3">
          <h2 className="text-[18px] font-extrabold tracking-[-0.01em]">{t("discover.companies")}</h2>
          <button
            type="button"
            aria-label={t("discover.follow.close")}
            title={t("discover.follow.close")}
            onClick={close}
            className="grid size-[34px] place-items-center rounded-[9px] bg-fill text-ink2"
          >
            <Icon name="x" size={16} />
          </button>
        </div>
        <Follow shell={shell} store={store} say={say} />
        {said !== undefined && ("line" in said ? <p role="status" className="text-[13px] font-semibold text-accText">{said.line}</p> : <Refused shell={shell} {...said} />)}
        {sources.length === 0 ? (
          <p className="text-[13px] text-ink3">{t("discover.follow.none")}</p>
        ) : (
          <ul aria-label={t("discover.companies")} className="min-h-0 divide-y divide-line overflow-y-auto">
            {sources.map((source) => (
              <Company key={source.url} shell={shell} source={source} stop={(name, url) => void stop(name, url)} />
            ))}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
