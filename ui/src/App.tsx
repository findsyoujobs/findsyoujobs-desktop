import { useState, useSyncExternalStore } from "react";
import type { ApplicantStore } from "./applicant/store";
import { Applications } from "./applications/Applications";
import { type ApplicationsStore, inProgress } from "./applications/tracker";
import { Discover } from "./discover/Discover";
import type { DiscoverStore } from "./discover/store";
import { Failure } from "./Failure";
import { LiveView } from "./live/LiveView";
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
import { type Screen, Sidebar } from "./Sidebar";
import { Banners } from "./usage/holds";
import type { UsageStore } from "./usage/store";
import { Usage } from "./usage/Usage";
import { useWide } from "./useWide";
import type { WantedStore } from "./wanted/store";

function columns(wide: boolean): string {
  return `grid h-screen ${wide ? "grid-cols-[216px_minmax(0,1fr)]" : "grid-cols-[68px_minmax(0,1fr)]"}`;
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

type Place = Exclude<Screen, "settings"> | Section | "live";

function Main({ shell, discover, applicant, applications, live, resume, models, wanted, mailbox, usage, referrals, wide, place, open }: Stores & { shell: Ready; wide: boolean; place: Place; open: (place: Place) => void }) {
  function track(id: string): void {
    applications.open(id);
    open("applications");
  }

  switch (place) {
    case "discover":
      return <Discover shell={shell} store={discover} models={models} usage={usage} referrals={referrals} wide={wide} set={open} applications={applications} track={track} />;
    case "applications":
      return <Applications shell={shell} store={applications} models={models} applicant={applicant} watch={() => open("live")} />;
    case "live":
      return (
        <LiveView
          shell={shell}
          store={live}
          applications={applications}
          leave={() => open("applications")}
          queue={() => {
            applications.close();
            open("applications");
          }}
        />
      );
    case "referrals":
      return <Referrals shell={shell} store={referrals} discover={() => open("discover")} settings={() => open("asks")} />;
    case "resume":
      return <MyResume shell={shell} store={resume} />;
    case "usage":
      return <Usage shell={shell} store={usage} open={() => open("discover")} />;
    case "general":
    case "models":
    case "wanted":
    case "applicant":
    case "mailbox":
    case "asks":
    case "about":
      return <Settings shell={shell} discover={discover} applicant={applicant} models={models} wanted={wanted} mailbox={mailbox} applications={applications} usage={usage} referrals={referrals} wide={wide} section={place} open={open} />;
  }
}

function Screens({ shell, discover, applicant, applications, live, resume, models, wanted, mailbox, usage, referrals, wide }: Stores & { shell: Ready; wide: boolean }) {
  const [place, setPlace] = useState<Place>("discover");
  const { jobs } = useSyncExternalStore(discover.subscribe, discover.read);
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);
  const { people } = useSyncExternalStore(referrals.subscribe, referrals.read);
  const { usage: spend, holds, paidExtra } = useSyncExternalStore(usage.subscribe, usage.read);
  const summary = spend.phase === "shown" ? spend.summary : undefined;

  function go(screen: Screen): void {
    if (screen === "discover") discover.refresh();
    if (screen === "applications") applications.refresh();
    if (screen === "referrals") referrals.refresh();
    if (screen === "discover" || screen === "applications") models.load();
    setPlace(screen === "settings" ? "general" : screen);
  }

  function open(next: Place): void {
    if (next === "models" || next === "wanted") models.open();
    if (next === "wanted") wanted.open();
    if (next === "applicant") applicant.open();
    if (next === "live") live.open();
    if (next === "mailbox") {
      models.load();
      mailbox.open();
    }
    setPlace(next);
  }

  return (
    <div ref={sendReady} className={columns(wide)}>
      <Sidebar
        shell={shell}
        wide={wide}
        open={place === "discover" || place === "applications" || place === "referrals" || place === "resume" || place === "usage" || place === "live" ? place : "settings"}
        jobs={jobs.phase === "shown" ? jobs.list.unfiltered : 0}
        applications={list.phase === "listed" ? inProgress(list.cards) : 0}
        replies={people.phase === "listed" ? waitingOnYou(people.list) : 0}
        spent={summary?.last_7_days_usd}
        go={go}
      />
      <div className="grid min-h-0 min-w-0 grid-rows-[auto_minmax(0,1fr)]">
        <div>
          <ReferralsBanner shell={shell} store={referrals} open={place === "referrals" ? undefined : () => open("referrals")} />
          <Banners shell={shell} holds={holds} paidExtra={paidExtra} summary={summary} open={open} />
        </div>
        <Main shell={shell} discover={discover} applicant={applicant} applications={applications} live={live} resume={resume} models={models} wanted={wanted} mailbox={mailbox} usage={usage} referrals={referrals} wide={wide} place={place} open={open} />
      </div>
      <SignInSheet shell={shell} store={referrals} live={live} />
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

export function App({ store, onboarding, chrome, ...stores }: Stores & { store: ShellStore; onboarding: OnboardingStore; chrome: ChromeStore }) {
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
      return <Onboarding shell={shell} onboarding={onboarding} chrome={chrome} going={start} {...stores} />;
    case "finished":
      return <Screens shell={shell} {...stores} wide={wide} />;
  }
}
