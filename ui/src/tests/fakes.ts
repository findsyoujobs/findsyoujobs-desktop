import { vi } from "vitest";
import html from "../../index.html?raw";
import type { AppInfo, Settings, SettingsPatch } from "../api/types";

type Sent = { name: string; input: unknown };

const info: AppInfo = { version: "0.1.0", data_dir: "/data", os: "macos", arch: "aarch64", build: "release" };

export function fakeCore(kept: { settings?: Partial<Settings>; info?: Partial<AppInfo> } = {}) {
  const sent: Sent[] = [];
  const reported: unknown[] = [];
  const refusals = new Map<string, unknown>();
  const answers = new Map<string, unknown>();
  const holds = new Map<string, Promise<void>>();
  let settings: Settings = { language: "en", theme: "system", operations_retention_days: 90, log_retention_days: 30, ...kept.settings };
  vi.stubGlobal("reportError", (error: unknown) => {
    reported.push(error);
  });

  function run({ name, input }: Sent): unknown {
    switch (name) {
      case "app.info":
        return { ...info, ...kept.info };
      case "settings.get":
      case "settings.update":
        settings = { ...settings, ...(input as SettingsPatch) };
        return settings;
      default:
        return {};
    }
  }

  return {
    sent,
    reported,
    refusals,
    answers,
    holds,
    settings: () => settings,
    updates: () => sent.filter(({ name }) => name === "settings.update").map(({ input }) => input),
    async answer(_command: string, payload: unknown): Promise<unknown> {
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

export function fakeDisplay(first: { width?: number; dark?: boolean } = {}) {
  const display = { width: 1280, dark: false, ...first };
  const queries = new Set<FakeQuery>();

  function test(media: string): boolean {
    const width = /^\(min-width: (\d+)px\)$/.exec(media)?.[1];
    if (width !== undefined) {
      return display.width >= Number(width);
    }
    if (media === "(prefers-color-scheme: dark)") {
      return display.dark;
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

export async function openPage(): Promise<void> {
  const page = new DOMParser().parseFromString(html, "text/html");
  for (const { name } of [...document.documentElement.attributes]) {
    document.documentElement.removeAttribute(name);
  }
  document.documentElement.lang = page.documentElement.lang;
  document.head.innerHTML = page.head.innerHTML;
  document.body.innerHTML = page.body.innerHTML;
  vi.resetModules();
  await import("../main");
}
