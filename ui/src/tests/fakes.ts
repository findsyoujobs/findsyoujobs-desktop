import { screen, within } from "@testing-library/dom";
import type { UserEvent } from "@testing-library/user-event";
import { vi } from "vitest";
import html from "../../index.html?raw";
import type { Input } from "../api/client";
import type { AppInfo, Application, InstalledChrome, Missing, Prefs, Resume, Routes, Settings, SettingsPatch, Step } from "../api/types";
import { fakeApplying } from "./fake-applying";
import { fakeChats } from "./fake-chats";
import { fakeLive } from "./fake-live";
import { fakeMail } from "./fake-mail";
import { fakeModels } from "./fake-models";
import { fakeReferrals } from "./fake-referrals";
import { fakeRuns } from "./fake-runs";
import { fakeSends } from "./fake-sends";
import { fakeUsage } from "./fake-usage";
import { fakeWanted } from "./fake-wanted";
import { fakeTracker } from "./tracker";

type Sent = { name: string; input: unknown };

export const chrome: InstalledChrome = { version: "143.0.7499.110", path: "/Applications/Google Chrome.app", found_at_start: true, needs: null };
const info: AppInfo = { version: "0.1.0", data_dir: "/data", os: "macos", arch: "aarch64", build: "release" };

export function fakeCore(kept: { settings?: Partial<Settings>; info?: Partial<AppInfo>; resume?: Resume; applications?: Application[]; step?: Step; prefs?: Partial<Prefs> } = {}) {
  const sent: Sent[] = [];
  const reported: unknown[] = [];
  const refusals = new Map<string, unknown>();
  const answers = new Map<string, unknown>();
  const holds = new Map<string, Promise<void>>();
  let settings: Settings = { country: "US", language: "en", theme: "system", operations_retention_days: 90, log_retention_days: 30, scoring_cap: 4, spend_limit_month_usd: 25, spend_limit_day_usd: 3, extra_usage_allowed: false, autopilot_apply: true, stops_before_submit: false, ...kept.settings };
  let resume = kept.resume ?? null;
  const tracker = fakeTracker(kept.applications ?? []);
  const usage = fakeUsage();
  const applying = fakeApplying();
  const live = fakeLive();
  const chats = fakeChats();
  const mail = fakeMail();
  const referrals = fakeReferrals();
  const runs = fakeRuns();
  const sends = fakeSends();
  const wanted = fakeWanted(kept.step ?? "done", kept.prefs ?? {});
  const models = fakeModels(() => resume !== null && wanted.prefs().titles_call === null);
  vi.stubGlobal("reportError", (error: unknown) => {
    reported.push(error);
  });

  /** Asks a model for titles once the core has a resume and a model to read it, as the core does by itself. */
  function askForTitles(): void {
    const { routes } = models.run("llm.routes.get", {}) as Routes;
    if (resume !== null && routes.some(({ kind, model }) => kind === "extract" && model !== null)) wanted.askOnce();
  }

  /** What the core lacks before it can score a job. */
  function missing(): Missing | null {
    const { routes } = models.run("llm.routes.get", {}) as Routes;
    if (resume === null) return "resume";
    return routes.some(({ kind, model }) => kind === "score" && model !== null) ? null : "model";
  }

  function run({ name, input }: Sent): unknown {
    switch (name) {
      case "app.info":
        return { ...info, ...kept.info };
      case "browser.status":
        return { chrome };
      case "settings.get":
      case "settings.update":
        settings = { ...settings, ...(input as SettingsPatch) };
        return settings;
      case "countries.list":
        return {
          countries: [
            { code: "DE", currency: "EUR" },
            { code: "FR", currency: "EUR" },
            { code: "IN", currency: "INR" },
            { code: "US", currency: "USD" },
          ],
        };
      case "jobs.list":
        return { counts: { all: 0, new: 0, closed: 0, trashed: 0, left_out: 0 }, older: 0, hidden: 0, unclear: 0, unclear_unread: 0, to_score: [], price: null, gave_up: 0, gave_up_by: null, unfiltered: 0, jobs: [] };
      case "scoring.status":
        return { missing: missing(), run: null, ended: null };
      case "operations.list":
        return { operations: [], total: 0 };
      case "sources.list":
        return { sources: [], job_boards: [], company_systems: 0, missing: [], last_scan: null, scan_every: wanted.prefs().scan_every, next_scan_at: null };
      case "runs.list":
        return runs.list(input as Input<"runs.list">);
      case "sends.list":
        return sends.list(input as Input<"sends.list">);
      case "resume.get":
        return resume;
      case "resume.import": {
        const { filename, bytes } = input as Input<"resume.import">;
        if (!filename.endsWith(".md")) {
          throw new Error(`the fake core reads only .md files. Set the answer or the refusal the importer gives for ${filename}`);
        }
        const markdown = new TextDecoder().decode(Uint8Array.from(atob(bytes), (letter) => letter.charCodeAt(0)));
        return { markdown, format: "md", warnings: [] };
      }
      case "resume.save": {
        const { is_edit = false, ...source } = input as Input<"resume.save">;
        resume = { source_filename: null, ...source, version: (resume?.version ?? 0) + 1, updated_at: 0, warnings: [] };
        wanted.resumeSaved(is_edit);
        askForTitles();
        return resume;
      }
      case "llm.providers.connect":
      case "llm.routes.set_all":
      case "llm.routes.set":
        models.run(name, input);
        askForTitles();
        return models.run(name === "llm.providers.connect" ? "llm.providers.list" : "llm.routes.get", {});
      default:
        return wanted.run(name, input, settings.country) ?? tracker(name, input) ?? applying.run(name, input) ?? live.run(name, input) ?? chats.run(name, input) ?? mail.run(name, input) ?? referrals.run(name, input) ?? usage.run(name, input, settings) ?? models.run(name, input);
    }
  }

  return {
    sent,
    reported,
    refusals,
    answers,
    holds,
    live,
    mail,
    referrals,
    runs,
    sends,
    models,
    wanted,
    usage,
    applying,
    chats,
    settings: () => settings,
    resume: () => resume,
    updates: () => sent.filter(({ name }) => name === "settings.update").map(({ input }) => input),
    async answer(command: string, payload: unknown): Promise<unknown> {
      if (command === "plugin:event|listen") return 1;
      if (command === "frames") {
        live.connect((payload as { channel: Parameters<typeof live.connect>[0] }).channel);
        return null;
      }
      const call = payload as Sent;
      sent.push({ name: call.name, input: call.input });
      await holds.get(call.name);
      if (refusals.has(call.name)) {
        throw refusals.get(call.name);
      }
      return answers.has(call.name) ? answers.get(call.name) : run(call);
    },
  };
}

/** Holds the core's answer to `action` until the test lets it go. */
export function hold(core: FakeCore, action: string): () => void {
  let answer = (): void => undefined;
  core.holds.set(action, new Promise<void>((resolve) => (answer = resolve)));
  return () => answer();
}

export type FakeCore = ReturnType<typeof fakeCore>;

class FakeQuery extends EventTarget {
  constructor(
    readonly media: string,
    private readonly test: (media: string) => boolean,
  ) {
    super();
  }

  get matches(): boolean {
    return this.test(this.media);
  }
}

export function fakeDisplay(first: { width?: number; dark?: boolean; calm?: boolean } = {}) {
  const display = { width: 1280, dark: false, calm: false, ...first };
  const queries = new Set<FakeQuery>();

  function test(media: string): boolean {
    const width = /^\(min-width: (\d+)px\)$/.exec(media)?.[1];
    if (width !== undefined) {
      return display.width >= Number(width);
    }
    if (media === "(prefers-color-scheme: dark)") {
      return display.dark;
    }
    if (media === "(prefers-reduced-motion: reduce)") {
      return display.calm;
    }
    throw new Error(`the fake display cannot answer the media query ${media}`);
  }

  vi.stubGlobal("matchMedia", (media: string) => {
    const query = new FakeQuery(media, test);
    queries.add(query);
    return query;
  });

  return {
    change(next: { width?: number; dark?: boolean }): void {
      const before = Array.from(queries, (query) => [query, query.matches] as const);
      Object.assign(display, next);
      for (const [query, matched] of before) {
        if (query.matches !== matched) {
          query.dispatchEvent(new Event("change"));
        }
      }
    },
  };
}

/** Gives jsdom the 2 methods of the dialog, the scroll and the animation that it lacks. */
function fakeMethods(): void {
  Object.assign(HTMLDialogElement.prototype, {
    showModal(this: HTMLDialogElement) {
      this.open = true;
    },
    close(this: HTMLDialogElement) {
      this.open = false;
    },
  });
  Object.assign(HTMLElement.prototype, { scrollIntoView: () => undefined, animate: () => ({ play: () => undefined, pause: () => undefined }) });
}

export async function openPage(): Promise<void> {
  const page = new DOMParser().parseFromString(html, "text/html");
  for (const { name } of [...document.documentElement.attributes]) {
    document.documentElement.removeAttribute(name);
  }
  document.documentElement.lang = page.documentElement.lang;
  document.head.innerHTML = page.head.innerHTML;
  document.body.innerHTML = page.body.innerHTML;
  fakeMethods();
  vi.resetModules();
  await import("../main");
}

/** Presses My resume, the fourth button of the sidebar. */
export async function openResume(user: UserEvent): Promise<void> {
  const [sidebar] = await screen.findAllByRole("navigation");
  await user.click(within(sidebar as HTMLElement).getAllByRole("button")[3] as HTMLElement);
}

/** Presses Settings, the last button of the sidebar, and waits for General. */
export async function openSettings(user: UserEvent): Promise<void> {
  const [sidebar] = await screen.findAllByRole("navigation");
  await user.click(within(sidebar as HTMLElement).getAllByRole("button").at(-1) as HTMLElement);
  await screen.findAllByRole("combobox");
}
