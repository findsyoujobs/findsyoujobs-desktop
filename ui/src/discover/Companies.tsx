import { type FormEvent, useState } from "react";
import type { FollowedSource } from "../api/types";
import { Dialog } from "../Dialog";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { DiscoverStore, Failed } from "./store";
import { Avatar } from "../Avatar";
import { boardName, count, moment } from "./words";

const example = "https://boards.greenhouse.io/company";

type Props = { shell: Ready; store: DiscoverStore; sources: readonly FollowedSource[]; failed: Failed | undefined; close: () => void };

function Follow({ shell: { t }, store }: Pick<Props, "shell" | "store">) {
  const [url, setUrl] = useState("");
  const [asked, setAsked] = useState<{ waiting: boolean; error?: unknown }>({ waiting: false });

  async function follow(event: FormEvent): Promise<void> {
    event.preventDefault();
    setAsked({ waiting: true });
    try {
      await store.follow(url.trim());
      setUrl("");
      setAsked({ waiting: false });
    } catch (error: unknown) {
      reportError(error);
      setAsked({ waiting: false, error });
    }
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
            dir="ltr"
            inputMode="url"
            spellCheck={false}
            value={url}
            placeholder={example}
            onChange={({ target }) => setUrl(target.value)}
            className="h-[38px] min-w-0 flex-1 rounded-[10px] bg-fill px-3 text-[13.5px] font-medium text-ink placeholder:text-ink3"
          />
          <button
            type="submit"
            disabled={asked.waiting || url.trim() === ""}
            className="min-h-[38px] shrink-0 rounded-[10px] bg-acc px-4 text-[13.5px] font-bold text-white disabled:opacity-50"
          >
            {t("discover.follow.add")}
          </button>
        </div>
      </div>
      {asked.error !== undefined && <Failure t={t} title={t("discover.follow.failed")} error={asked.error} />}
    </form>
  );
}

function Company({ shell: { t, settings }, store, source }: Pick<Props, "shell" | "store"> & { source: FollowedSource }) {
  const { url, last_read } = source;
  const name = source.company ?? url.replace("https://", "");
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
        onClick={() => store.unfollow(url)}
        className="min-h-[34px] shrink-0 rounded-[9px] bg-fill px-3 text-[13px] font-semibold"
      >
        {t("discover.follow.stop")}
      </button>
    </li>
  );
}

/** The job boards the user follows: what the last scan got from each, and the field that adds 1. */
export function Companies({ shell, store, sources, failed, close }: Props) {
  const { t } = shell;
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
        <Follow shell={shell} store={store} />
        {failed?.act === "unfollow" && <Failure t={t} title={t("discover.failed.unfollow")} error={failed.error} />}
        {sources.length === 0 ? (
          <p className="text-[13px] text-ink3">{t("discover.follow.none")}</p>
        ) : (
          <ul aria-label={t("discover.companies")} className="min-h-0 divide-y divide-line overflow-y-auto">
            {sources.map((source) => (
              <Company key={source.url} shell={shell} store={store} source={source} />
            ))}
          </ul>
        )}
      </div>
    </Dialog>
  );
}
