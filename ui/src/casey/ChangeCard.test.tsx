/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test } from "vitest";
import type { SourceKind } from "../api/types";
import { chat, message, step } from "../tests/fake-chats";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";

afterEach(clearMocks);

const [on, off] = [["true"], ["false"]];

const cards: [did: string, tool: string, source: SourceKind, about: string, turned: string[][], words: string[]][] = [
  ["turned a board off", "sources.set_enabled", "job_board", "hackernews", [on, off], ["Job board turned off", "Hacker News", "Before: On. Now: Off."]],
  ["turned a board on", "sources.set_enabled", "job_board", "weworkremotely", [off, on], ["Job board turned on", "We Work Remotely", "Before: Off. Now: On."]],
  ["followed a board that was off", "sources.follow", "job_board", "remotive", [off, on], ["Job board followed", "Remotive", "Before: Off. Now: On."]],
  ["followed a board that was on", "sources.follow", "job_board", "remotive", [], ["Job board followed", "Remotive"]],
  ["unfollowed a board", "sources.unfollow", "job_board", "remotive", [], ["Job board no longer followed", "Remotive"]],
  ["followed a company with the name of a job board", "sources.follow", "company", "indeed", [], ["Company followed", "indeed"]],
  ["unfollowed a company", "sources.unfollow", "company", "https://boards.greenhouse.io/kelpie", [], ["Company no longer followed", "boards.greenhouse.io/kelpie"]],
  ["followed a feed", "sources.follow", "feed", "https://djangojobs.net/jobs/latest/feed/rss", [], ["Feed followed", "djangojobs.net/jobs/latest/feed/rss"]],
  ["unfollowed a feed", "sources.unfollow", "feed", "https://djangojobs.net/jobs/latest/feed/rss", [], ["Feed no longer followed", "djangojobs.net/jobs/latest/feed/rss"]],
];

test.each(cards)("R5.40, R13.2: Casey %s, and the card says what it did to which board, feed or company", async (_, tool, source, about, [from, to], words) => {
  const core = fakeCore();
  const fields = from && to ? [{ name: "is_enabled", from, to }] : [];
  core.chats.keep(chat("Today", {}, [message("Do it."), step(tool, "Do it", "done", { change: { source, about: [about], can_undo: true, fields } })]));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await userEvent.setup().click(await screen.findByRole("button", { name: /Casey$/ }));
  const card = within(await screen.findByRole("log")).getByRole("region");
  const shown = [...card.querySelectorAll("h3, p")].map(({ textContent }) => textContent.replace(/, \d+:\d\d [AP]M$/, ""));
  expect(shown).toEqual(words);
  expect(within(card).getByText(/^\d+:\d\d [AP]M$/).className).toBe("whitespace-nowrap");
  expect(card.getAttribute("aria-label")).toBe(words[1]);
});
