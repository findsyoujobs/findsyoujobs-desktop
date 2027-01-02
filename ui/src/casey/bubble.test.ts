/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { formOf, runOf } from "../tests/fake-applying";
import { fakeScreen } from "../tests/fake-live";
import { job as sought, person } from "../tests/fake-referrals";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { form } from "../tests/fake-sends";
import { nothingUsed } from "../tests/fake-usage";
import { job, jobList, row } from "../tests/jobs";
import { laidOut, pageNow, type Window } from "../tests/laid-out";
import { application } from "../tests/tracker";

const smallest = { width: 1024, height: 680 };
const many = Array.from({ length: 30 }, (_, at) => `${at + 1}`);

function full() {
  const queued = many.map((number) => {
    const made = application(`Engineer ${number}`, `Tideline ${number}`, "queued");
    return { ...made, card: { ...made.card, origin: "discovered" as const, applied_at: null, is_sent: false } };
  });
  const markdown = `# Asha Raman\n\n## Experience\n\n${many.map((number) => `- Moved service ${number}`).join("\n")}\n`;
  const core = fakeCore({ applications: queued, resume: { markdown, source_format: "md", source_filename: null, version: 1, updated_at: 0, warnings: [] } });
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")]));
  core.answers.set("jobs.get", job({ description: many.map((number) => `- Run service ${number}`).join("\n") }));
  core.referrals.hold({}, sought("Backend Engineer", "Tideline", { people: many.map((number) => person(`Mira ${number}`, { contact_id: number })) }));
  core.sends.hold(...many.map((number) => form(`Company ${number}`)));
  core.usage.show({ total: { ...nothingUsed, calls: 30 }, models: many.map((number) => ({ provider: "openrouter", model: `open/${number}`, cost_sources: ["unknown"], used: nothingUsed })) });
  core.answers.set("apply.get", formOf("Engineer 1", { going: { operation_id: "op-1", state: "running", waits_for: null } }));
  core.answers.set("operations.get", runOf("op-1"));
  core.answers.set("documents.get", { application_id: "Engineer 1", document: null, writing: null, failed: null, refused: null });
  return core;
}

/** The px between Casey's button and the last row of a page that is scrolled to its end, or the browser of a row, or the strip under the list of Activity. */
function rooms(page: Document, title: string): number[] {
  const button = (page.querySelector("[aria-label='Open Casey']") as Element).getBoundingClientRect();
  const browser = page.querySelector("[aria-label='The page the app is working on'] > div:last-child");
  const { left, right, top, bottom } = button;
  const covered = [...page.querySelectorAll("main button, main select")].map((one) => one.getBoundingClientRect()).filter((one) => one.left < right && one.right > left && one.top < bottom && one.bottom > top);
  if (title === "A row" && covered.length > 0) return [-covered.length];
  if (title === "A row" && browser) return [button.top - browser.getBoundingClientRect().bottom];
  const strip = page.querySelector("p[role='status']")?.parentElement;
  const older = [...(strip?.querySelectorAll("button") ?? [])].map((turn) => turn.getBoundingClientRect());
  const beside = title === "Activity" ? older.map((turn) => Math.min(button.left - turn.right, page.documentElement.clientHeight - turn.bottom)) : [];
  const panes = [...page.querySelectorAll("main .scroll-pane")].filter((pane) => pane.scrollHeight > pane.clientHeight);
  const under = panes.map((pane) => {
    pane.scrollTop = pane.scrollHeight;
    return button.top - (pane.lastElementChild as Element).getBoundingClientRect().bottom;
  });
  return [...under, ...beside];
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("in the smallest window the last row of each page scrolls clear of Casey's button, and the browser of a row and the strip under Activity end before it", async () => {
  mockIPC(full().answer, { shouldMockEvents: true });
  fakeDisplay({ width: smallest.width });
  fakeScreen(smallest);
  await openPage();
  const user = userEvent.setup();
  const pages = new Map<string, Window>();
  for (const [title, ...way] of [
    ["Discover", "Discover", /^AI Engineer/],
    ["My resume", "My resume"],
    ["Referrals", "Referrals"],
    ["Activity", "Activity"],
    ["Usage", /^Usage/],
    ["AI models", "Settings", "AI models"],
    ["Applicant details", "Applicant details"],
    ["Applications", "Applications"],
    ["A row", /^Tideline 1:/],
  ] as [string, ...(string | RegExp)[]][]) {
    for (const name of way) await user.click(await screen.findByRole("button", { name }));
    await vi.waitFor(() => expect(document.querySelector("main[aria-busy='true'], main [aria-busy='true']:not([aria-label])")).toBeNull());
    pages.set(title, { ...smallest, html: pageNow() });
  }
  const row = pages.get("A row");
  const steps = await laidOut(new Map(row && [["A row", row]]), (page) => (page.querySelector("main [aria-label='History']") as Element).getBoundingClientRect().width);
  expect(steps.get("A row")).toBe(320);
  const measured = await laidOut(pages, rooms);
  expect([...measured.keys()]).toEqual([...pages.keys()]);
  expect([...measured].filter(([, px]) => px.length === 0 || px.some((room) => room < 11))).toEqual([]);
}, 120_000);
