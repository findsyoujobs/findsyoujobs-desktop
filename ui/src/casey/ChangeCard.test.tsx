/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test } from "vitest";
import { chat, message, step } from "../tests/fake-chats";
import { fakeCore, fakeDisplay, openPage } from "../tests/fakes";

afterEach(clearMocks);

const [on, off] = [["true"], ["false"]];

/** What Casey did, what its card is about, the old and the new value of the board's switch, and the words of the card. */
test.each<[string, string, string, string[][], string[]]>([
  ["turned a board off", "sources.set_enabled", "hackernews", [on, off], ["Job board turned off", "Hacker News", "Before: On. Now: Off."]],
  ["turned a board on", "sources.set_enabled", "weworkremotely", [off, on], ["Job board turned on", "We Work Remotely", "Before: Off. Now: On."]],
  ["followed a board that was off", "sources.follow", "remotive", [off, on], ["Job board followed", "Remotive", "Before: Off. Now: On."]],
  ["followed a board that was on", "sources.follow", "remotive", [], ["Job board followed", "Remotive"]],
  ["unfollowed a board", "sources.unfollow", "remotive", [], ["Job board no longer followed", "Remotive"]],
  ["followed a company whose name is a word of JavaScript's", "sources.follow", "constructor", [], ["Company followed", "constructor"]],
  ["unfollowed a company", "sources.unfollow", "https://boards.greenhouse.io/kelpie", [], ["Company no longer followed", "boards.greenhouse.io/kelpie"]],
])("R5.40, R13.2: Casey %s, and the card says what it did to which board or company", async (_, tool, source, [from, to], words) => {
  const core = fakeCore();
  const fields = from && to ? [{ name: "is_enabled", from, to }] : [];
  core.chats.keep(chat("Today", {}, [message("Do it."), step(tool, "Do it", "done", { change: { about: [source], can_undo: true, fields } })]));
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await userEvent.setup().click(await screen.findByRole("button", { name: /Casey$/ }));
  const card = within(await screen.findByRole("log")).getByRole("region");
  const shown = [...card.querySelectorAll("h3, p")].map(({ textContent }) => textContent.replace(/, \d+:\d\d [AP]M$/, ""));
  expect(shown).toEqual(words);
  expect(card.getAttribute("aria-label")).toBe(words[1]);
});
