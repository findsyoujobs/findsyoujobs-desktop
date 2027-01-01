/** @vitest-environment jsdom */
import { execFile } from "node:child_process";
import { mkdtemp, rm } from "node:fs/promises";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import css from "../index.css?inline";
import { formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { job as sought, person } from "../tests/fake-referrals";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { nothingUsed } from "../tests/fake-usage";
import { job, jobList, row } from "../tests/jobs";
import { application } from "../tests/tracker";

const smallest = { width: 1024, height: 680 };
const many = Array.from({ length: 30 }, (_, at) => `${at + 1}`);
const chromes: Partial<Record<string, string>> = {
  darwin: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
  linux: "/usr/bin/google-chrome",
  win32: "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
};

function full() {
  const queued = many.map((number) => {
    const made = application(`Engineer ${number}`, "Tideline", "queued");
    return { ...made, card: { ...made.card, origin: "discovered" as const, applied_at: null, is_sent: false } };
  });
  const markdown = `# Asha Raman\n\n## Experience\n\n${many.map((number) => `- Moved service ${number}`).join("\n")}\n`;
  const core = fakeCore({ applications: queued, resume: { markdown, source_format: "md", source_filename: null, version: 1, updated_at: 0, warnings: [] } });
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")]));
  core.answers.set("jobs.get", job({ description: many.map((number) => `- Run service ${number}`).join("\n") }));
  core.referrals.hold({}, sought("Backend Engineer", "Tideline", { people: many.map((number) => person(`Mira ${number}`, { contact_id: number })) }));
  core.usage.show({ total: { ...nothingUsed, calls: 30 }, models: many.map((number) => ({ provider: "openrouter", model: `open/${number}`, cost_sources: ["unknown"], used: nothingUsed })) });
  core.answers.set("apply.get", formOf("Engineer 1", { going: { operation_id: "op-1", state: "running", waits_for: null } }));
  core.answers.set("operations.get", runOf("op-1"));
  return core;
}

/** Lays each page out in a window of the smallest size, in the Chrome of this computer, and scrolls it to its end. Answers the px between each last row and Casey's button. */
async function roomsIn(pages: Map<string, string>): Promise<Record<string, number[]>> {
  const measure = (): void => {
    const rooms = [...document.querySelectorAll("iframe")].map((frame) => {
      const page = frame.contentDocument as Document;
      const button = (page.querySelector("[aria-label='Open Casey']") as Element).getBoundingClientRect();
      const strip = page.querySelector("p[role='status']")?.parentElement;
      const panes = [...page.querySelectorAll("main .scroll-pane")].filter((pane) => pane.scrollHeight > pane.clientHeight);
      const below = panes.map((pane) => {
        pane.scrollTop = pane.scrollHeight;
        return button.top - (pane.lastElementChild as Element).getBoundingClientRect().bottom;
      });
      return [frame.title, frame.title === "Live view" && strip ? [button.left - strip.getBoundingClientRect().right] : below];
    });
    const answer = new XMLHttpRequest();
    answer.open("POST", "/rooms", false);
    answer.send(JSON.stringify(Object.fromEntries(rooms) as unknown));
  };
  const sheet = document.createElement("body");
  for (const [title, page] of pages) {
    const frame = Object.assign(document.createElement("iframe"), { title, srcdoc: page });
    frame.style.cssText = `width: ${smallest.width}px; height: ${smallest.height}px; border: 0`;
    sheet.append(frame);
  }
  let rooms = "";
  const server = createServer((asked, answer) => {
    let body = "";
    asked.on("data", (part) => (body += part));
    asked.on("end", () => {
      if (asked.url === "/rooms") rooms = body;
      answer.setHeader("content-type", "text/html; charset=utf-8");
      answer.end(asked.url === "/" ? `<!doctype html>${sheet.outerHTML}<script>addEventListener("load", ${measure})</script>` : "");
    });
  });
  const profile = await mkdtemp(join(tmpdir(), "bubble-"));
  try {
    await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
    const { port } = server.address() as AddressInfo;
    const flags = ["--headless", "--disable-gpu", "--no-first-run", "--use-mock-keychain", "--disable-updater-scheduler", `--user-data-dir=${profile}`, "--dump-dom"];
    await promisify(execFile)(chromes[process.platform] ?? "", [...flags, `http://127.0.0.1:${port}/`]);
    return JSON.parse(rooms) as Record<string, number[]>;
  } finally {
    server.close();
    await rm(profile, { recursive: true, force: true, maxRetries: 9 });
  }
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("in the smallest window the last row of each page scrolls clear of Casey's button, and the live view's strip ends before it", async () => {
  mockIPC(full().answer, { shouldMockEvents: true });
  fakeDisplay({ width: smallest.width });
  fakeScreen(smallest);
  await openPage();
  const user = userEvent.setup();
  const pages = new Map<string, string>();
  for (const [title, ...way] of [
    ["Discover", "Discover", /^AI Engineer/],
    ["My resume", "My resume"],
    ["Referrals", "Referrals"],
    ["Usage", /^Usage/],
    ["AI models", "Settings", "AI models"],
    ["Applicant details", "Applicant details"],
    ["Applications", "Applications"],
    ["Live view", /Engineer 1Tideline/, "Open live view"],
  ] as [string, ...(string | RegExp)[]][]) {
    for (const name of way) await user.click(await screen.findByRole("button", { name }));
    await vi.waitFor(() => expect(document.querySelector("main[aria-busy='true'], main [aria-busy='true']:not([aria-label])")).toBeNull());
    const style = document.createElement("style");
    style.textContent = css;
    pages.set(title, `<!doctype html><html lang="en"><head>${style.outerHTML}</head>${document.body.outerHTML}</html>`);
  }
  const rooms = Object.entries(await roomsIn(pages));
  expect(rooms.map(([title]) => title)).toEqual([...pages.keys()]);
  expect(rooms.filter(([, px]) => px.length === 0 || px.some((room) => room < 11))).toEqual([]);
}, 120_000);
