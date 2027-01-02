import { useState, useSyncExternalStore } from "react";
import type { Nudge } from "./api/types";
import type { ApplicantStore } from "./applicant/store";
import { Applications } from "./applications/Applications";
import type { ApplicationsStore } from "./applications/tracker";
import { CaseyWindow } from "./casey/CaseyWindow";
import type { ChatsStore } from "./casey/chats";
import { viewOf } from "./casey/view";
import { Discover } from "./discover/Discover";
import type { DiscoverStore } from "./discover/store";
import { Failure } from "./Failure";
import { RowView } from "./live/RowView";
import { ScanView } from "./live/ScanView";
import type { LiveStore } from "./live/store";
import type { ChromeStore } from "./onboarding/chrome";
import { Onboarding } from "./onboarding/Onboarding";
import type { OnboardingStore } from "./onboarding/store";
import { sendReady } from "./ready";
import { ReferralsBanner } from "./referrals/Banner";
import { Referrals } from "./referrals/Referrals";
import { SignInSheet } from "./referrals/SignIn";
import type { ReferralsStore } from "./referrals/store";
import { waitingOnYou } from "./referrals/words";
import { Blocks, MyResume } from "./resume/MyResume";
import type { ResumeStore } from "./resume/resume";
import type { MailboxStore } from "./settings/mail";
import type { ModelsStore } from "./settings/models";
import { type Section, Settings } from "./settings/Settings";
import type { Ready, ShellStore } from "./shell";
import { type Screen, Sidebar, scanRow } from "./Sidebar";
import { Banners } from "./usage/holds";
import type { UsageStore } from "./usage/store";
import { Usage } from "./usage/Usage";
import { useWide } from "./useWide";
import type { WantedStore } from "./wanted/store";

function columns(wide: boolean): string {
  return `grid h-screen ${wide ? "grid-cols-[224px_minmax(0,1fr)]" : "grid-cols-[64px_minmax(0,1fr)]"}`;
}

function Waiting({ wide }: { wide: boolean }) {
  return (
    <div className={columns(wide)}>
      <div className="border-e border-line" />
      <main aria-busy="true" className="flex max-w-[976px] flex-col gap-4 px-7 pt-[68px]">
        <Blocks />
      </main>
    </div>
  );
}

type Stores = { discover: DiscoverStore; applicant: ApplicantStore; applications: ApplicationsStore; live: LiveStore; resume: ResumeStore; models: ModelsStore; wanted: WantedStore; mailbox: MailboxStore; usage: UsageStore; referrals: ReferralsStore };

type Place = Exclude<Screen, "settings"> | Section | "row" | typeof scanRow;

function Main({ shell, discover, applicant, applications, live, resume, models, wanted, mailbox, usage, referrals, chats, wide, place, open, track }: Stores & { shell: Ready; chats: ChatsStore; wide: boolean; place: Place; open: (place: Place) => void; track: (id: string) => void }) {
  switch (place) {
    case "discover":
      return <Discover shell={shell} store={discover} models={models} usage={usage} referrals={referrals} wide={wide} set={open} applications={applications} track={track} ask={chats.about} />;
    case "applications":
      return <Applications shell={shell} store={applications} models={models} go={open} />;
    case "row":
      return <RowView shell={shell} live={live} applications={applications} chats={chats} models={models} wide={wide} go={open} card={track} />;
    case "scan":
      return <ScanView shell={shell} live={live} applications={applications} chats={chats} wide={wide} close={() => open("discover")} />;
    case "referrals":
      return <Referrals shell={shell} store={referrals} applications={applications} discover={() => open("discover")} settings={() => open("asks")} />;
    case "resume":
      return <MyResume shell={shell} store={resume} />;
    case "usage":
      return <Usage shell={shell} store={usage} open={() => open("discover")} />;
    case "general":
    case "models":
    case "wanted":
    case "applying":
    case "applicant":
    case "mailbox":
    case "asks":
    case "about":
      return <Settings shell={shell} discover={discover} applicant={applicant} models={models} wanted={wanted} mailbox={mailbox} applications={applications} usage={usage} referrals={referrals} wide={wide} section={place} open={open} />;
  }
}

function Screens({ shell, discover, applicant, applications, live, resume, models, wanted, mailbox, usage, referrals, chats, wide }: Stores & { shell: Ready; chats: ChatsStore; wide: boolean }) {
  const [at, setPlace] = useState<Place>("discover");
  const found = useSyncExternalStore(discover.subscribe, discover.read);
  const tracked = useSyncExternalStore(applications.subscribe, applications.read);
  const { people } = useSyncExternalStore(referrals.subscribe, referrals.read);
  const { jobs } = found;
  const { usage: spend, holds, paidExtra } = useSyncExternalStore(usage.subscribe, usage.read);
  const summary = spend.phase === "shown" ? spend.summary : undefined;
  const row = at === "row" ? tracked.opened?.id : undefined;
  const place = at === "row" && row === undefined ? "applications" : at;
  const isScan = place === scanRow;
  const behind = place === "row" ? "applications" : isScan ? "discover" : place;
  const screen = behind === "discover" || behind === "applications" || behind === "referrals" || behind === "resume" || behind === "usage" ? behind : "settings";

  /** The application of a split view closes with it, so it does not stand over the next screen. */
  function leave(next: Place): void {
    if (row !== undefined && next !== "row") applications.close();
    setPlace(next);
  }

  function go(screen: Screen): void {
    if (screen === "discover") discover.refresh();
    if (screen === "applications") applications.refresh();
    if (screen === "referrals") referrals.refresh();
    if (screen === "discover" || screen === "applications") models.load();
    leave(screen === "settings" ? "general" : screen);
  }

  function open(next: Place): void {
    if (next === "models" || next === "wanted") models.open();
    if (next === "wanted") wanted.open();
    if (next === "applicant") applicant.open();
    if (next === "mailbox") {
      models.load();
      mailbox.open();
    }
    leave(next);
  }

  function track(id: string): void {
    open("applications");
    applications.open(id);
  }

  function watch(id: string): void {
    applications.open(id);
    open("row");
  }

  function follow(nudge: Nudge): void {
    go(nudge.type === "reply" ? "applications" : "discover");
    if (nudge.type === "reply") applications.open(nudge.application_id);
    if (nudge.type === "great_fit") discover.select(nudge.job_id);
    if (nudge.type === "new_jobs") discover.look({ tab: "new" });
  }

  return (
    <div ref={sendReady} className={columns(wide)}>
      <Sidebar
        shell={shell}
        wide={wide}
        open={place === "row" || isScan ? undefined : screen}
        row={isScan ? scanRow : row}
        jobs={jobs.phase === "shown" ? jobs.list.unfiltered : 0}
        applications={applications}
        live={live}
        waiting={people.phase === "listed" ? waitingOnYou(people.list) : 0}
        spent={summary?.last_7_days_usd}
        go={go}
        track={watch}
        watchScan={() => leave(scanRow)}
      />
      <div className="grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)]">
        <div>
          <ReferralsBanner shell={shell} store={referrals} open={place === "referrals" ? undefined : () => open("referrals")} />
          <Banners shell={shell} holds={holds} paidExtra={paidExtra} summary={summary} open={open} />
        </div>
        <Main shell={shell} discover={discover} applicant={applicant} applications={applications} live={live} resume={resume} models={models} wanted={wanted} mailbox={mailbox} usage={usage} referrals={referrals} chats={chats} wide={wide} place={place} open={open} track={track} />
      </div>
      <SignInSheet shell={shell} store={referrals} live={live} />
      <CaseyWindow shell={shell} store={chats} models={models} view={viewOf(shell.t, screen, isScan ? { ...found, detail: undefined } : found, tracked)} wide={wide} hasField={place === "row" || isScan} open={open} follow={follow} />
    </div>
  );
}

function Broken({ shell: { t }, error, retry }: { shell: Pick<Ready, "t">; error: unknown; retry: () => void }) {
  return (
    <main ref={sendReady} className="mx-auto flex h-screen max-w-[560px] flex-col justify-center px-7">
      <Failure t={t} title={t("failed.title")} error={error} again={t("failed.retry")} retry={retry} />
    </main>
  );
}

export function App({ store, onboarding, chrome, chats, ...stores }: Stores & { store: ShellStore; onboarding: OnboardingStore; chrome: ChromeStore; chats: ChatsStore }) {
  const shell = useSyncExternalStore(store.subscribe, store.read);
  const start = useSyncExternalStore(onboarding.subscribe, onboarding.read);
  const wide = useWide();
  if (shell.phase === "failed") return <Broken shell={shell} error={shell.error} retry={shell.retry} />;
  if (shell.phase === "waiting") return <Waiting wide={wide} />;
  switch (start.phase) {
    case "loading":
      return <Waiting wide={wide} />;
    case "unopened":
      return <Broken shell={shell} error={start.error} retry={onboarding.open} />;
    case "going":
      return (
        <>
          <Onboarding shell={shell} onboarding={onboarding} chrome={chrome} going={start} {...stores} />
          <SignInSheet shell={shell} store={stores.referrals} live={stores.live} />
        </>
      );
    case "finished":
      return <Screens shell={shell} {...stores} chats={chats} wide={wide} />;
  }
}
