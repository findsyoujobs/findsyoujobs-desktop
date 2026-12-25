import { useState, useSyncExternalStore } from "react";
import { Failure } from "./Failure";
import { sendReady } from "./ready";
import { Blocks, MyResume } from "./resume/MyResume";
import type { ResumeStore } from "./resume/resume";
import type { ModelsStore } from "./settings/models";
import { type Section, Settings } from "./settings/Settings";
import type { Ready, ShellStore } from "./shell";
import { Sidebar } from "./Sidebar";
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

type Stores = { resume: ResumeStore; models: ModelsStore };

function Screens({ shell, resume, models, wide }: Stores & { shell: Ready; wide: boolean }) {
  const [place, setPlace] = useState<"resume" | Section>("resume");
  const open = (section: Section): void => {
    if (section === "models") models.open();
    setPlace(section);
  };
  return (
    <div ref={sendReady} className={columns(wide)}>
      <Sidebar t={shell.t} wide={wide} open={place === "resume" ? "resume" : "settings"} go={(screen) => setPlace(screen === "resume" ? "resume" : "general")} />
      {place === "resume" ? <MyResume shell={shell} store={resume} /> : <Settings shell={shell} models={models} wide={wide} section={place} open={open} />}
    </div>
  );
}

export function App({ store, resume, models }: Stores & { store: ShellStore }) {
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
      return <Screens shell={shell} resume={resume} models={models} wide={wide} />;
  }
}
