import type { InstalledChrome } from "../api/types";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import type { Answer, ChromeStore } from "./chrome";

type Props = { shell: Ready; store: ChromeStore };

function Found({ shell: { t }, chrome }: { shell: Ready; chrome: InstalledChrome }) {
  return (
    <>
      <div className="flex items-center gap-3 rounded-[14px] bg-listBg px-3.5 py-3 ring-1 ring-line">
        <span className="grid size-9 shrink-0 place-items-center rounded-[9px] bg-goodSoft text-goodInk">
          <Icon name="window" size={18} />
        </span>
        <div className="min-w-0 flex-1">
          <p className="text-14 font-bold">{`${t("onboarding.step.chrome")} ${chrome.version}`}</p>
          <p className="text-12.5 wrap-anywhere text-ink3">
            <bdi dir="ltr">{chrome.path}</bdi>
            {chrome.found_at_start && ` · ${t("onboarding.chrome.at_start")}`}
          </p>
        </div>
        <span className="inline-flex shrink-0 items-center gap-[5px] rounded-full bg-goodSoft px-[9px] py-[3px] text-12 font-bold text-goodInk">
          <Icon name="check" size={13} />
          {t("models.state.ready")}
        </span>
      </div>
      <p className="text-14 leading-1.55 text-ink2">{t("onboarding.chrome.profile")}</p>
    </>
  );
}

type Lack = { title: string; line: string; waits: string };

function Lacking({ shell: { t }, store, lack }: Props & { lack: Lack }) {
  const way = "inline-flex min-h-9 items-center gap-1.5 rounded-[10px] px-3.5 text-13.5";
  return (
    <>
      <div role="alert" className="flex gap-2.5 rounded-xl bg-warnSoft p-3.5">
        <span className="pt-px text-warnInk">
          <Icon name="alert" size={17} />
        </span>
        <div className="flex min-w-0 flex-1 flex-col gap-1.5">
          <p className="text-14 font-bold">{lack.title}</p>
          <p className="text-13 leading-1.5 text-ink2">{lack.line}</p>
          <div className="flex flex-wrap gap-2 pt-1">
            <button type="button" onClick={store.download} className={`${way} bg-acc font-bold text-white`}>
              {t("onboarding.chrome.download")}
              <Icon name="external" size={14} />
            </button>
            <button type="button" onClick={store.ask} className={`${way} bg-panel font-semibold ring-1 ring-line`}>
              <Icon name="refresh" size={14} />
              {t("onboarding.chrome.check")}
            </button>
          </div>
        </div>
      </div>
      <p className="text-13.5 leading-1.55 text-ink2">{lack.waits}</p>
    </>
  );
}

/** What the app knows of Google Chrome, and how the user gets it. */
export function ChromeBody({ shell, store, answer }: Props & { answer: Answer | undefined }) {
  const { t, system } = shell;
  switch (answer?.phase) {
    case undefined:
      return null;
    case "ready":
      return <Found shell={shell} chrome={answer.chrome} />;
    case "missing":
      return <Lacking shell={shell} store={store} lack={{ title: t(`onboarding.chrome.missing.${system}`), line: t("onboarding.chrome.install"), waits: t("onboarding.chrome.waits") }} />;
    case "old":
      return <Lacking shell={shell} store={store} lack={{ title: t("onboarding.chrome.old", { version: answer.version }), line: t("onboarding.chrome.update", { needs: answer.needs }), waits: t("onboarding.chrome.waits_update") }} />;
    case "failed":
      return <Failure t={t} title={t("onboarding.chrome.failed")} line={t("onboarding.chrome.reinstall")} error={answer.error} again={t("onboarding.chrome.check")} retry={store.ask} isWarning />;
  }
}
