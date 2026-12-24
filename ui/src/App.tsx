import { useState, useSyncExternalStore } from "react";
import { Failure } from "./Failure";
import { sendReady } from "./ready";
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
      <main aria-busy="true" className={`grid ${wide ? "grid-cols-[236px_minmax(0,1fr)]" : "grid-cols-[212px_minmax(0,1fr)]"}`}>
        <div className="border-e border-line bg-panel" />
        <div className="flex max-w-[776px] flex-col gap-4 px-7 pt-[66px]">
          <div className="h-[132px] rounded-2xl bg-fill" />
          <div className="h-[92px] rounded-2xl bg-fill" />
        </div>
      </main>
    </div>
  );
}

function Screens({ shell, wide }: { shell: Ready; wide: boolean }) {
  const [section, setSection] = useState<Section>("general");
  return (
    <div ref={sendReady} className={columns(wide)}>
      <Sidebar t={shell.t} wide={wide} openSettings={() => setSection("general")} />
      <Settings shell={shell} wide={wide} section={section} open={setSection} />
    </div>
  );
}

export function App({ store }: { store: ShellStore }) {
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
      return <Screens shell={shell} wide={wide} />;
  }
}
