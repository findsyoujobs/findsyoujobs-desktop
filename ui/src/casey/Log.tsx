import { useState } from "react";
import type { ActionName } from "../api/client";
import type { ChatMessage, ChatStep } from "../api/types";
import { count, lasted } from "../discover/words";
import { Icon, type IconName } from "../icons";
import type { Ready } from "../shell";
import { Working } from "./Working";

type Group = ActionName extends `${infer Name}.${string}` ? Name : never;

const icons: Readonly<Record<Group, IconName>> = {
  app: "external",
  applicant: "db",
  applications: "briefcase",
  apply: "window",
  asks: "people",
  browser: "window",
  chats: "chat",
  contacts: "people",
  countries: "globe",
  documents: "doc",
  jobs: "eye",
  llm: "spark",
  mail: "mail",
  nudges: "chat",
  onboarding: "flag",
  operations: "activity",
  people: "people",
  places: "pin",
  prefs: "gear",
  referrals: "people",
  resume: "doc",
  scan: "globe",
  scoring: "spark",
  settings: "gear",
  sources: "globe",
  titles: "spark",
  usage: "chart",
};

export function iconOf(tool: string): IconName {
  return icons[tool.split(".")[0] as Group];
}

function markOf({ state, tool }: ChatStep): IconName {
  if (state === "running") return "refresh";
  return state === "failed" || state === "stopped" ? "alert" : iconOf(tool);
}

type LogProps = { shell: Ready; steps: readonly ChatMessage[]; took: number; since: number | undefined };

/** What Casey did before it answered, 1 line for each tool. It stands open while the turn goes on, and `since` says from when. */
export function Log({ shell: { t, settings: { language } }, steps, took, since }: LogProps) {
  const [picked, setOpen] = useState<boolean>();
  const isLive = since !== undefined;
  const isOpen = picked ?? isLive;
  const actions = t("casey.actions", { count: steps.length, number: count(language, steps.length) });
  return (
    <div className="flex flex-col gap-1">
      <button type="button" aria-expanded={isOpen} onClick={() => setOpen(!isOpen)} className={`flex items-center gap-1 self-start py-0.5 text-12.5 font-semibold ${isLive ? "text-accText" : "text-ink3"}`}>
        {isLive ? <Working words={t("casey.working_on", { seconds: "\n", actions })} since={since} /> : t("casey.worked", { time: lasted(language, took, "narrow"), actions })}
        <span className={isOpen ? "" : "-rotate-90 rtl:rotate-90"}>
          <Icon name="down" size={13} />
        </span>
      </button>
      {isOpen && (
        <ol className="flex flex-col gap-[5px] border-s-2 border-line ps-2.5 pt-1.5 pb-0.5">
          {steps.map(({ id, text, step }) => step && (
            <li key={id} className={`flex items-start gap-[7px] text-12.5 leading-1.4 ${step.state === "running" ? "text-accText" : "text-ink3"}`}>
              <span className={`shrink-0 pt-0.5 ${step.state === "running" ? "" : "text-mute"}`}>
                <Icon name={markOf(step)} size={13} />
              </span>
              <span dir="auto" className="min-w-0 break-words">{step.error_code === null ? text : `${text} · ${t(`error.${step.error_code}`)}`}</span>
            </li>
          ))}
        </ol>
      )}
    </div>
  );
}
