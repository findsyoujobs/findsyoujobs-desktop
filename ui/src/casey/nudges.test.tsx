/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel, type Nudge } from "../api/types";
import { violations } from "../tests/axe";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";
import { job, jobList, row } from "../tests/jobs";
import { application } from "../tests/tracker";

const reply: Nudge = { type: "reply", application_id: "Data Engineer", company: "Kelpie Pay" };
const fit: Nudge = { type: "great_fit", job_id: "2", title: "Data Engineer", company: "Kelpie Pay", score: 91 };
const fresh: Nudge = { type: "new_jobs", number: 1204 };

async function launch(nudge: Nudge | null, kept: Parameters<typeof fakeCore>[0] = {}) {
  const core = fakeCore(kept);
  core.answers.set("nudges.next", { nudge });
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await screen.findByRole("button", { name: "Open Casey" });
  return { core, user: userEvent.setup() };
}

function lines({ children }: HTMLElement): (string | null)[] {
  return [...children].map(({ textContent }) => textContent);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("R13.13: a reply is a note beside the bubble, and a press opens its application", async () => {
  const { user } = await launch(reply, { applications: [application("Data Engineer", "Kelpie Pay", "interviewing")] });
  const note = await screen.findByRole("button", { name: /^Kelpie Pay replied to your application\./ });
  expect(lines(note)).toEqual(["Kelpie Pay replied to your application.", "Open the application"]);
  expect(await violations()).toEqual([]);
  await user.click(note);
  expect((await screen.findByRole("heading", { name: "Applications" })).tagName).toBe("H1");
  expect(await screen.findByRole("heading", { name: "Data Engineer" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: /replied to your application/ })).toBeNull();
});

test("ui.md section 4.8: the note is 272 px wide and 14 px from the bubble, their lower edges are level, and its corner beside Casey is the sharp one", async () => {
  await launch(reply);
  const note = (await screen.findByRole("button", { name: /^Kelpie Pay replied to your application\./ })).parentElement;
  const bubble = screen.getByRole("button", { name: "Open Casey" });
  const shape = (element: Element | null | undefined, of: RegExp): string[] => [...(element?.classList ?? [])].filter((style) => of.test(style));
  expect(shape(note, /^(absolute|relative|fixed|start|end|top|bottom|w|m[xytbse]?|rounded)\b/)).toEqual(["absolute", "end-[78px]", "bottom-0", "w-[272px]", "rounded-[18px]", "rounded-ee-[6px]"]);
  expect(note?.parentElement?.closest(".absolute, .relative, .fixed"), "the note is placed from the bubble's own corner").toBe(bubble.parentElement);
  expect(shape(bubble.firstElementChild, /^size\b/), "78 px from the corner is 14 px from a bubble of 64 px").toEqual(["size-16"]);
});

test("R13.13: a great fit opens the job, and new jobs open their tab", async () => {
  const first = await launch(fit);
  first.core.answers.set("jobs.get", job({ id: "2", title: "Data Engineer" }));
  await first.user.click(screen.getByRole("button", { name: /^My resume/ }));
  const best = await screen.findByRole("button", { name: /^Data Engineer at Kelpie Pay is a great fit\./ });
  expect(lines(best)).toEqual(["Data Engineer at Kelpie Pay is a great fit. Its score is 91.", "Open the job"]);
  await first.user.click(best);
  await waitFor(() => expect(first.core.sent).toContainEqual({ name: "jobs.get", input: { id: "2" } }));
  expect(await screen.findByRole("heading", { name: "Discover" })).toBeTruthy();

  first.core.answers.set("jobs.list", jobList([row("1", "AI Engineer", { is_new: true })]));
  first.core.answers.set("nudges.next", { nudge: fresh });
  await emit(eventChannel, { type: "operation.changed", id: "scan-1", kind: "scan", state: "succeeded", progress: null, progress_note: null, error_code: null });
  const news = await screen.findByRole("button", { name: /^New jobs since yesterday/ });
  expect(lines(news)).toEqual(["New jobs since yesterday: 1,204", "Show the new jobs"]);
  await first.user.click(news);
  await waitFor(() => expect(first.core.sent.filter(({ name }) => name === "jobs.list").at(-1)?.input).toMatchObject({ tab: "new" }));
});

test("SRI-217: the job of a great fit stays open although the list on the screen does not have it", async () => {
  const { core, user } = await launch(fit);
  core.answers.set("jobs.list", jobList([row("1", "AI Engineer")]));
  core.answers.set("jobs.get", job({ id: "2", title: "Data Engineer" }));
  await user.click(await screen.findByRole("button", { name: /^Data Engineer at Kelpie Pay is a great fit\./ }));
  const lists = () => core.sent.filter(({ name }) => name === "jobs.list").length;
  const before = lists();
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(lists()).toBeGreaterThan(before));
  await screen.findByRole("article", { name: "Data Engineer" });
  await waitFor(() => expect(core.sent.at(-1)).toEqual({ name: "jobs.get", input: { id: "2" } }));
});

test("R13.13: the x closes the note, and an open window covers it", async () => {
  const { user } = await launch(fresh);
  const name = /^New jobs since yesterday: 1,204/;
  await screen.findByRole("button", { name });
  await user.click(screen.getByRole("button", { name: "Open Casey" }));
  await screen.findByRole("dialog", { name: "Casey" });
  expect(screen.queryByRole("button", { name })).toBeNull();
  await user.click(screen.getByRole("button", { name: "Minimize Casey" }));
  await screen.findByRole("button", { name });
  await user.click(screen.getByRole("button", { name: "Hide this message" }));
  expect(screen.queryByRole("button", { name })).toBeNull();
});
