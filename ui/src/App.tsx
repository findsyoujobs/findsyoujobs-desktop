import { useState, useSyncExternalStore } from "react";
import { Applications } from "./applications/Applications";
import { type ApplicationsStore, inProgress } from "./applications/tracker";
import { Discover } from "./discover/Discover";
import type { DiscoverStore } from "./discover/store";
import { Failure } from "./Failure";
import { sendReady } from "./ready";
import { Blocks, MyResume } from "./resume/MyResume";
import type { ResumeStore } from "./resume/resume";
import type { ModelsStore } from "./settings/models";
import { type Section, Settings } from "./settings/Settings";
import type { Ready, ShellStore } from "./shell";
import { type Screen, Sidebar } from "./Sidebar";
import { useWide } from "./useWide";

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

type Stores = { discover: DiscoverStore; applications: ApplicationsStore; resume: ResumeStore; models: ModelsStore };

type Place = Exclude<Screen, "settings"> | Section;

function Main({ shell, discover, applications, resume, models, wide, place, open }: Stores & { shell: Ready; wide: boolean; place: Place; open: (place: Place) => void }) {
  function track(id: string): void {
    applications.open(id);
    open("applications");
  }

  switch (place) {
    case "discover":
      return <Discover shell={shell} store={discover} wide={wide} set={open} track={track} />;
    case "applications":
      return <Applications shell={shell} store={applications} />;
    case "resume":
      return <MyResume shell={shell} store={resume} />;
    case "general":
    case "models":
    case "about":
      return <Settings shell={shell} models={models} wide={wide} section={place} open={open} />;
  }
}

function Screens({ shell, discover, applications, resume, models, wide }: Stores & { shell: Ready; wide: boolean }) {
  const [place, setPlace] = useState<Place>("discover");
  const { jobs } = useSyncExternalStore(discover.subscribe, discover.read);
  const { list } = useSyncExternalStore(applications.subscribe, applications.read);

  function go(screen: Screen): void {
    if (screen === "discover") discover.refresh();
    setPlace(screen === "settings" ? "general" : screen);
  }

  function open(next: Place): void {
    if (next === "models") models.open();
    setPlace(next);
  }

  return (
    <div ref={sendReady} className={columns(wide)}>
      <Sidebar
        shell={shell}
        wide={wide}
        open={place === "general" || place === "models" || place === "about" ? "settings" : place}
        jobs={jobs.phase === "shown" ? jobs.list.unfiltered : 0}
        applications={list.phase === "listed" ? inProgress(list.cards) : 0}
        go={go}
      />
      <Main shell={shell} discover={discover} applications={applications} resume={resume} models={models} wide={wide} place={place} open={open} />
    </div>
  );
}

export function App({ store, discover, applications, resume, models }: Stores & { store: ShellStore }) {
  const shell = useSyncExternalStore(store.subscribe, store.read);
  const wide = useWide();
  switch (shell.phase) {
    case "waiting":
      return <Waiting wide={wide} />;
    case "failed":
      return (
        <main ref={sendReady} className="mx-auto flex h-screen max-w-[560px] flex-col justify-center px-7">
          <Failure t={shell.t} title={shell.t("failed.title")} error={shell.error} again={shell.t("failed.retry")} retry={shell.retry} />
        </main>
      );
    case "ready":
      return <Screens shell={shell} discover={discover} applications={applications} resume={resume} models={models} wide={wide} />;
  }
}
