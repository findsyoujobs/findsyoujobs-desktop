import { useSyncExternalStore } from "react";
import { CoreError } from "../api/client";
import type { PeopleAccount } from "../api/types";
import { Dialog } from "../Dialog";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { Address, Picture, Skeleton } from "../live/Picture";
import type { LiveStore } from "../live/store";
import type { Ready } from "../shell";
import type { ReferralsStore } from "./store";
import { queued } from "./words";

const quiet = "h-8 rounded-[9px] bg-panel px-3 text-13 font-semibold shadow-flat";
const strong = "h-8 rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white";

type Props = { shell: Ready; store: ReferralsStore; live: LiveStore };

function SitePage({ shell: { t }, live, account: { site } }: { shell: Ready; live: LiveStore; account: PeopleAccount }) {
  const { pages, drawn, failed } = useSyncExternalStore(live.subscribe, live.read);
  const page = pages.find(({ application_id, board }) => application_id === null && board === null);
  const isShown = page !== undefined && drawn === page.id;
  const cover = failed ? <div className="absolute inset-0 bg-panel p-[18px]"><Failure t={t} title={t("live.failed")} error={failed.error} again={t("failed.retry")} retry={failed.retry} /></div> : !isShown && <Skeleton />;
  return (
    <>
      {page && <Address url={page.url} />}
      <section aria-label={t("referrals.sheet.page", { site })} aria-busy={!isShown && failed === undefined} className="flex min-h-0 flex-1 flex-col">
        {page ? <Picture key={page.id} t={t} store={live} page={page} isAtWork={false} cover={cover} /> : <div className="relative min-h-0 flex-1 overflow-hidden rounded-xl bg-panel shadow-flat">{cover}</div>}
      </section>
    </>
  );
}

/** In front of every screen while the candidate signs in: the site's own page, and then how it ended. */
export function SignInSheet({ shell, store, live }: Props) {
  const { t, settings } = shell;
  const { people, signIn, failed } = useSyncExternalStore(store.subscribe, store.read);
  if (signIn === undefined || people.phase !== "listed") return null;
  const { account } = people.list;
  const { site } = account;
  const { ended } = signIn;
  const name = t("referrals.sign_in", { site });
  const isIn = ended === "signed_in";
  const waiting = queued(people.list).length;

  function next(): string {
    if (account.state === "to_continue") return t("referrals.banner.to_continue_line");
    return waiting === 0 ? t("referrals.sheet.ready") : t("referrals.sheet.again", { count: waiting, number: count(settings.language, waiting) });
  }

  return (
    <Dialog name={name} close={store.leaveSignIn} panel={`w-full gap-3 rounded-2xl p-[22px] text-13.5 leading-1.5 ${ended === undefined ? "h-full max-w-[1040px]" : "max-w-[440px]"}`}>
      <h2 className="text-16 font-bold">{name}</h2>
      {ended === undefined && (
        <>
          <p className="text-ink2">{t("referrals.sheet.line", { site })}</p>
          <SitePage shell={shell} live={live} account={account} />
        </>
      )}
      {ended !== undefined && !isIn && (
        <Failure t={t} title={t("referrals.sheet.failed")} error={new CoreError("people.connect", ended, "")} line={ended === "people_signed_out" ? t("referrals.sheet.over") : undefined} again={t("failed.retry")} retry={store.connect} />
      )}
      {failed?.act === "connect" && <Failure t={t} title={t("referrals.failed.connect")} error={failed.error} />}
      <div className="flex items-center gap-2">
        {(ended === undefined || isIn) && (
          <p role="status" className={`flex min-w-0 flex-1 items-center gap-2 font-semibold ${isIn ? "text-goodInk" : "text-mute"}`}>
            <span className="shrink-0">
              <Icon name={isIn ? "check" : "clock"} size={16} />
            </span>
            {isIn ? `${t("referrals.sheet.in")} ${next()}` : t("referrals.sheet.waiting", { site })}
          </p>
        )}
        <button type="button" onClick={store.leaveSignIn} className={`ms-auto shrink-0 ${isIn ? strong : quiet}`}>
          {t(isIn ? "discover.done" : ended === undefined ? "resume.cancel" : "applications.detail.close")}
        </button>
      </div>
    </Dialog>
  );
}
