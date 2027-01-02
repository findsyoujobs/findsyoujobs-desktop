/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Application, type ApplicationCard, type Event, eventChannel, type LivePage } from "./api/types";
import { violations } from "./tests/axe";
import { fakeCore, fakeDisplay, openPage } from "./tests/fakes";
import { laidOut, pageNow } from "./tests/laid-out";
import { application } from "./tests/tracker";

function row(company: string, more: Partial<ApplicationCard>): Application {
  const made = application(company, company, more.stage ?? "queued");
  return { ...made, card: { ...made.card, origin: "discovered", ...more } };
}

const waits = row("Lumon Labs", { form: "captcha", needs_user: true, is_sent: false, applied_at: null });
const fills = row("Brightloop", { form: "filling", is_sent: false, applied_at: null });
const sent = row("Nexwave", { stage: "applied" });
const gone = row("Northwind", { stage: "rejected", is_settled: true });

function page(company: string, is_taken = false): LivePage {
  return { id: 7, application_id: company, board: null, url: "https://boards.example/7", frames_a_second: 0, answers: null, is_taken, pause: "no" };
}

type Start = { applications?: Application[]; pages?: LivePage[]; width?: number; language?: "de" | "ar" };

async function launch({ applications = [waits, sent, fills, gone], pages = [], width = 1280, language }: Start = {}) {
  const core = fakeCore({ applications, ...(language && { settings: { language } }) });
  core.live.hold(...pages);
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay({ width });
  await openPage();
  const sidebar = within((await screen.findAllByRole("navigation"))[0] as HTMLElement);
  await sidebar.findByRole("button", { name: /^Lumon Labs:/ });
  return { core, user: userEvent.setup(), sidebar };
}

type Bar = Awaited<ReturnType<typeof launch>>["sidebar"];

function group(sidebar: Bar, name: string): HTMLDetailsElement {
  const found = sidebar.getByText(name).closest("details");
  if (found === null) throw new Error(`no group ${name}`);
  return found;
}

function companies(within_: HTMLElement): (string | undefined)[] {
  return [...within_.querySelectorAll("button:not([aria-haspopup])")].map((one) => one.getAttribute("aria-label")?.split(":")[0]);
}

function ringed(sidebar: Bar, company: string): boolean {
  return sidebar.getByRole("button", { name: new RegExp(`^${company}:`) }).querySelector(".at-work") !== null;
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("each application stands in 1 of 3 groups, those at work first, and Settled starts folded", async () => {
  const { sidebar } = await launch();
  expect(companies(group(sidebar, "Needs you"))).toEqual(["Lumon Labs"]);
  expect(companies(group(sidebar, "Working"))).toEqual(["Brightloop", "Nexwave"]);
  expect(companies(group(sidebar, "Settled"))).toEqual(["Northwind"]);
  expect(["Needs you", "Working", "Settled"].map((name) => group(sidebar, name).open)).toEqual([true, true, false]);
  expect(sidebar.getByText("Working").textContent).toBe("Working2");
  expect(await violations()).toEqual([]);
});

test("a group with no row does not show", async () => {
  const { sidebar } = await launch({ applications: [waits] });
  expect(sidebar.queryByText("Working")).toBeNull();
  expect(sidebar.queryByText("Settled")).toBeNull();
});

test("a settled application that still asks something stands in Settled and is no need", async () => {
  const { user, sidebar } = await launch({ applications: [waits, row("Old Co", { form: "captcha", needs_user: true, is_sent: false, is_settled: true })] });
  expect(companies(group(sidebar, "Settled"))).toEqual(["Old Co"]);
  expect(sidebar.getByText("Needs you").textContent).toBe("Needs you1");
  await user.click(sidebar.getByRole("button", { name: "Applications" }));
  expect(await screen.findByText("2 in progress · Needs you: 1")).toBeTruthy();
});

test("a row whose employer wrote of an interview stands in Needs you until the candidate saw the mail", async () => {
  const news = { kind: "interview", received_at: Date.UTC(2026, 11, 30), due_on: null } as const;
  const { sidebar } = await launch({ applications: [waits, row("Harbour", { stage: "interviewing", news, has_new_mail: true, needs_user: true }), sent] });
  expect(companies(group(sidebar, "Needs you"))).toEqual(["Lumon Labs", "Harbour"]);
  expect(companies(group(sidebar, "Working"))).toEqual(["Nexwave"]);
});

test("a row leaves Needs you, and both counts go down, once the candidate has its interview mail in front of them", async () => {
  const news = { kind: "interview", received_at: Date.UTC(2026, 11, 30), due_on: null } as const;
  const { user, sidebar } = await launch({ applications: [waits, row("Harbour", { stage: "interviewing", news, has_new_mail: true, mail_to_answer: "interview", needs_user: true })] });
  await user.click(sidebar.getByRole("button", { name: "Applications" }));
  expect(await screen.findByText("2 in progress · Needs you: 2")).toBeTruthy();
  await user.click(sidebar.getByRole("button", { name: /^Harbour:/ }));
  await waitFor(() => expect(companies(group(sidebar, "Working"))).toEqual(["Harbour"]));
  expect(sidebar.getByText("Needs you").textContent).toBe("Needs you1");
  await user.click(sidebar.getByRole("button", { name: "Applications" }));
  expect(await screen.findByText("2 in progress · Needs you: 1")).toBeTruthy();
});

test.each([["assessment", "Coding test or task"], ["interview", "Interview"], ["offer", "Offer"]] as const)("a row says that it waits for a look at a mail with an %s that fits 2 applications or that a later mail hides", async (mail_to_answer, kind) => {
  const news = { kind: "confirmation", received_at: Date.UTC(2026, 11, 30), due_on: null } as const;
  const mail = { stage: "applied", has_new_mail: true, mail_to_answer, needs_user: true } as const;
  const { sidebar } = await launch({ applications: [waits, row("Harbour", mail), row("Kelpie Pay", { ...mail, news })] });
  for (const company of ["Harbour", "Kelpie Pay"]) {
    expect(sidebar.getByRole("button", { name: `${company}: New mail · ${kind}` }).textContent).toContain(`New mail · ${kind}`);
  }
});

test("the hint of a row has 1 sign between what it says and what to do", async () => {
  const { sidebar } = await launch({ applications: [waits, row("Harbour", { form: "unconfirmed", needs_user: true })] });
  expect(sidebar.getByRole("button", { name: "Harbour: Was it sent? Tell the app" })).toBeTruthy();
});

test("the blue ring is on the row whose browser works, and goes with its page", async () => {
  const { core, sidebar } = await launch({ pages: [page("Brightloop")] });
  await waitFor(() => expect(ringed(sidebar, "Brightloop")).toBe(true));
  expect(ringed(sidebar, "Nexwave")).toBe(false);
  core.live.hold();
  await emit(eventChannel, { type: "browser.pages_changed" });
  await waitFor(() => expect(ringed(sidebar, "Brightloop")).toBe(false));
});

test("while the candidate has the page, its row says so and has no ring", async () => {
  const { sidebar } = await launch({ pages: [page("Brightloop", true)] });
  const held = await sidebar.findByRole("button", { name: "Brightloop: You have control" });
  expect(held.textContent).toContain("You have control");
  expect(ringed(sidebar, "Brightloop")).toBe(false);
});

test.each([["email_code", "It wants an email code"], ["captcha", "Stopped at a CAPTCHA"], ["submit", "Press Submit yourself"]] as const)("a row whose run waits for the candidate at the open page moves to Needs you with its reason, and goes back: %s", async (run_wants, reason) => {
  const mail = { has_new_mail: true, mail_to_answer: "interview" } as const;
  const { core, user, sidebar } = await launch({ applications: [waits, fills], pages: [page("Brightloop")] });
  await waitFor(() => expect(ringed(sidebar, "Brightloop")).toBe(true));
  core.answers.set("applications.list", { applications: [waits.card, { ...fills.card, ...mail, run_wants, needs_user: true }] });
  await emit(eventChannel, { type: "applications.changed" } satisfies Event);
  await waitFor(() => expect(companies(group(sidebar, "Needs you"))).toContain("Brightloop"));
  const moved = sidebar.getByRole("button", { name: `Brightloop: ${reason}` });
  expect(moved.textContent).toContain(reason);
  expect(moved.querySelector(".bg-active")).not.toBeNull();
  expect(ringed(sidebar, "Brightloop")).toBe(false);
  await user.click(sidebar.getByRole("button", { name: "Applications" }));
  expect(await screen.findByText("2 in progress · Needs you: 2")).toBeTruthy();
  core.answers.set("applications.list", { applications: [waits.card, fills.card] });
  await emit(eventChannel, { type: "applications.changed" } satisfies Event);
  await waitFor(() => expect(companies(group(sidebar, "Working"))).toEqual(["Brightloop"]));
  expect(ringed(sidebar, "Brightloop")).toBe(true);
});

test("a form that the app stopped before Submit as asked needs the candidate, though they have its page", async () => {
  const { sidebar } = await launch({ applications: [waits, { ...fills, card: { ...fills.card, run_wants: "look", needs_user: true } }], pages: [page("Brightloop", true)] });
  const held = await sidebar.findByRole("button", { name: "Brightloop: Ready for Submit" });
  expect(held.textContent).toContain("Ready for Submit");
  expect(companies(group(sidebar, "Needs you"))).toContain("Brightloop");
  expect(ringed(sidebar, "Brightloop")).toBe(false);
});

test("a press on a row opens its split view on the right, and the group that holds it unfolds", async () => {
  const { user, sidebar } = await launch();
  await user.click(sidebar.getByRole("button", { name: /^Nexwave:/ }));
  expect(await screen.findByRole("region", { name: "History" })).toBeTruthy();
  expect(screen.queryByRole("dialog")).toBeNull();
  const here = () => sidebar.getAllByRole("button", { current: "page" }).map((one) => one.getAttribute("aria-label"));
  expect(here()).toEqual(["Nexwave: Sent Nov 28"]);
  await user.click(await screen.findByRole("button", { name: "Mark as settled" }));
  await waitFor(() => expect(group(sidebar, "Settled").open).toBe(true));
  expect(here()).toEqual(["Nexwave: Sent Nov 28"]);
});

test("More marks a row as settled with 1 press, and the menu closes", async () => {
  const { core, user, sidebar } = await launch();
  await user.click(sidebar.getByRole("button", { name: "More: Nexwave" }));
  const menu = within(screen.getByRole("dialog", { name: "More: Nexwave" }));
  const mark = menu.getByRole("button", { name: "Mark as settled" });
  expect(mark.title).toBe("Moves it to Settled. A later change brings it back.");
  expect(await violations()).toEqual([]);
  await user.click(mark);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(core.sent.filter(({ name }) => name === "applications.set_settled").map(({ input }) => input)).toEqual([{ id: "Nexwave", is_settled: true }]);
  expect(companies(group(sidebar, "Settled")).sort()).toEqual(["Nexwave", "Northwind"]);
  expect(sidebar.queryByRole("button", { name: "More: Nexwave" })).toBeNull();
});

test("the menu of a row that a reply brings back stays closed", async () => {
  const { core, user, sidebar } = await launch();
  await user.click(sidebar.getByRole("button", { name: "More: Nexwave" }));
  await user.click(screen.getByRole("button", { name: "Mark as settled" }));
  await waitFor(() => expect(companies(group(sidebar, "Settled"))).toContain("Nexwave"));
  core.answers.set("applications.list", { applications: [waits, row("Nexwave", { stage: "interviewing" }), fills, gone].map(({ card }) => card) });
  await emit(eventChannel, { type: "chat.changed", id: "chat-1" });
  await waitFor(() => expect(companies(group(sidebar, "Working"))).toContain("Nexwave"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("a mark that the core refuses keeps the menu open with the reason, and the next press works", async () => {
  const { core, user, sidebar } = await launch();
  core.refusals.set("applications.set_settled", { code: "internal", detail: "disk full" });
  await user.click(sidebar.getByRole("button", { name: "More: Nexwave" }));
  const mark = screen.getByRole("button", { name: "Mark as settled" });
  await user.click(mark);
  expect((await screen.findByRole("alert")).textContent).toContain("The row did not settle");
  expect(companies(group(sidebar, "Working"))).toContain("Nexwave");
  core.refusals.clear();
  await user.click(mark);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(companies(group(sidebar, "Settled"))).toContain("Nexwave");
});

test("a failure on 1 row does not show in the menu of another", async () => {
  const { core, user, sidebar } = await launch();
  core.refusals.set("applications.set_settled", { code: "internal", detail: "disk full" });
  await user.click(sidebar.getByRole("button", { name: "More: Nexwave" }));
  await user.click(screen.getByRole("button", { name: "Mark as settled" }));
  await screen.findByRole("alert");
  await user.keyboard("{Escape}");
  await user.click(sidebar.getByRole("button", { name: "More: Brightloop" }));
  expect(screen.queryByRole("alert")).toBeNull();
});

test.each([["en", "224px"], ["ar", "24px"]] as const)("in %s the menu stands below its button, at the button's end", async (language, end) => {
  const { user, sidebar } = await launch({ language: language === "ar" ? language : undefined } as Start);
  const button = sidebar.getByRole("button", { name: /^[^:]+: Nexwave$/ });
  button.getBoundingClientRect = () => ({ x: 24, y: 300, width: 28, height: 28 }) as DOMRect;
  vi.stubGlobal("innerWidth", 276);
  await user.click(button);
  const panel = screen.getByRole("dialog").firstElementChild as HTMLElement;
  expect(panel.style.top).toBe("332px");
  expect(panel.style.getPropertyValue("inset-inline-end")).toBe(end);
});

test("in Arabic a company with a Latin name stands beside its avatar, like the line under it", async () => {
  await launch({ language: "ar" });
  const gaps = await laidOut(new Map([["ar", { width: 1280, height: 800, html: pageNow() }]]), (page) => {
    const row = page.querySelector("nav details button") as Element;
    const [avatar, ...lines] = [row.querySelector(".avatar"), ...row.querySelectorAll(".truncate")].map((one) => {
      const words = page.createRange();
      words.selectNodeContents(one as Element);
      return words.getBoundingClientRect();
    });
    return lines.map(({ x, width }) => (avatar as DOMRect).x - x - width);
  });
  const [name, line] = gaps.get("ar") ?? [];
  expect(name).toBeGreaterThan(5);
  expect(Math.abs((name ?? 0) - (line ?? 99))).toBeLessThan(2);
});

test.each(["en", "ar"] as const)("in %s a long company name is cut at its end, and its start shows", async (language) => {
  const names = ["Northwind Traders International Logistics", "شركة الرياح الشمالية للتجارة والخدمات اللوجستية"];
  await launch({ language: language === "ar" ? language : undefined, applications: [waits, ...names.map((name) => row(name, { needs_user: true }))] } as Start);
  const seen = await laidOut(new Map([[language, { width: 1280, height: 800, html: pageNow() }]]), (page) =>
    [...page.querySelectorAll("nav details button bdi")].slice(1).map((name) => {
      const box = name.getBoundingClientRect();
      const first = page.createRange();
      first.setStart(name.firstChild as Node, 0);
      first.setEnd(name.firstChild as Node, 1);
      const { left, right } = first.getBoundingClientRect();
      return { isCut: name.scrollWidth > name.clientWidth, startShows: left >= box.left - 1 && right <= box.right + 1 };
    }));
  expect(seen.get(language)).toEqual(names.map(() => ({ isCut: true, startShows: true })));
});

test("the focus ring of a row and of a group stays inside the column", async () => {
  await launch();
  const over = await laidOut(new Map([1280, 1024].map((width) => [String(width), { width, height: 800, html: pageNow() }])), (page) =>
    [...page.querySelectorAll<HTMLElement>("nav .scroll-pane :is(button:not([aria-haspopup]), summary)")].filter((one) => one.checkVisibility()).map((one) => {
      one.focus();
      const { outlineOffset, outlineWidth, outlineStyle } = getComputedStyle(one);
      const [own, pane] = [one, one.closest(".scroll-pane") as HTMLElement].map((part) => part.getBoundingClientRect()) as [DOMRect, DOMRect];
      const reach = Number.parseFloat(outlineOffset) + Number.parseFloat(outlineWidth);
      return { isShown: outlineStyle !== "none", isCut: own.left - reach < pane.left || own.right + reach > pane.right };
    }));
  for (const rows of over.values()) {
    expect(rows.length).toBeGreaterThan(2);
    for (const row of rows) expect(row).toEqual({ isShown: true, isCut: false });
  }
});

test("More shows while the keyboard focus is on it, and not before", async () => {
  await launch();
  const seen = await laidOut(new Map([["en", { width: 1280, height: 800, html: pageNow() }]]), (page) => {
    const more = page.querySelector("nav details button[aria-haspopup]") as HTMLElement;
    const before = getComputedStyle(more).opacity;
    more.style.transition = "none";
    more.focus();
    return [before, getComputedStyle(more).opacity];
  });
  expect(seen.get("en")).toEqual(["0", "1"]);
});

test("in a narrow window the icon of Applications has a dot and names the count while something needs the candidate", async () => {
  const { core, sidebar } = await launch({ width: 1024 });
  const icon = await sidebar.findByRole("button", { name: "Applications: Needs you: 1" });
  expect(icon.querySelector(".bg-active")).toBeTruthy();
  core.answers.set("applications.list", { applications: [fills.card, sent.card] });
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
  await waitFor(() => expect(sidebar.getByRole("button", { name: "Applications" }).querySelector(".bg-active")).toBeNull());
});

test("a narrow window shows the avatars of Needs you and Working alone, each with its whole name", async () => {
  const { sidebar } = await launch({ width: 1024 });
  expect(sidebar.getByRole("button", { name: "Lumon Labs: Stopped at a CAPTCHA. Finish it yourself" }).textContent).toBe("L");
  expect(sidebar.getByRole("button", { name: /^Nexwave:/ })).toBeTruthy();
  expect(sidebar.queryByRole("button", { name: /Northwind|^More/ })).toBeNull();
  expect(sidebar.queryByText("Settled")).toBeNull();
  expect(await violations()).toEqual([]);
});
