/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { type UserEvent, userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { type Event, eventChannel, type LimitOn, type MeterUse, type NotAsked, type PeopleAccount, type PersonStanding, type SitePause } from "../api/types";
import { violations } from "../tests/axe";
import { choices, ask, job, person } from "../tests/fake-referrals";
import { type FakeCore, fakeCore, fakeDisplay, hold, openPage } from "../tests/fakes";
import { application } from "../tests/tracker";

const hour = 3_600_000;
const day = 24 * hour;

function noon(): void {
  vi.useFakeTimers({ toFake: ["Date"], now: new Date(2026, 11, 15, 12) });
}

function at(time: number): string {
  return new Intl.DateTimeFormat("en", { hour: "numeric", minute: "2-digit" }).format(time);
}

const note = "Hi Rhea, I would like to get a referral for the role of Forward Deployed Engineer at Northwind Robotics.";
const more = "Hi Arun, thank you for the connection.";

function story(account: Partial<PeopleAccount> = {}, core: FakeCore = fakeCore()): FakeCore {
  const now = Date.now();
  const rhea = person("Rhea N.", { headline: "Staff Engineer, fleet software", standing: "queued", asks: [ask({ id: "ask-rhea", text: note, goes_at: now + 2 * hour })] });
  const dev = person("Dev P.", { standing: "queued", asks: [ask({ id: "ask-dev", text: "", goes_at: now + 3 * hour })] });
  const priya = person("Priya S.", { headline: "Engineering Manager, robotics", role: "hiring_manager", degree: 3 });
  const arun = person("Arun M.", {
    standing: "replied",
    since: now - hour,
    accepted_at: now - 20 * hour,
    asks: [ask({ id: "ask-arun", text: note, state: "sent", sent_at: now - 26 * hour, settled_at: now - 26 * hour }), ask({ id: "ask-arun-2", kind: "message", text: more, state: "sent", sent_at: now - 19 * hour, settled_at: now - 19 * hour })],
    replies: [{ quote: "Happy to refer you.", read_at: now - hour, answer: "other" }],
  });
  core.referrals.hold(
    account,
    job("Forward Deployed Engineer", "Northwind Robotics", { score: 89, applies_at: now + 50 * hour, people: [rhea, dev, priya] }),
    job("AI Engineer", "Halcyon Labs", { stage: "queued", score: 91, applies_at: null, applies_because: null, ended_at: now - hour, people: [arun] }),
  );
  return core;
}

async function launch(core: FakeCore) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  await screen.findAllByRole("navigation");
  return { core, user: userEvent.setup() };
}

async function open(core: FakeCore) {
  const { user } = await launch(core);
  const [sidebar] = screen.getAllByRole("navigation");
  await user.click(within(sidebar as HTMLElement).getAllByRole("button")[2] as HTMLElement);
  await screen.findByRole("heading", { level: 1 });
  return { core, user };
}

function press(user: UserEvent, name: string): Promise<void> {
  return screen.findByRole("button", { name }).then((button) => user.click(button));
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function tell(event: Event): Promise<void> {
  return emit(eventChannel, event);
}

function cells(table: HTMLElement): string[][] {
  const [, ...rows] = within(table).getAllByRole("row");
  return rows.map((row) => [...row.children].map((cell) => [...cell.children].map((part) => part.textContent).join(" | ") || (cell.textContent ?? "")));
}

afterEach(() => {
  clearMocks();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

test("with no account the screen says what the app does with it, what it never does and the risk, and Connect opens the sign-in", async () => {
  const { core, user } = await open(fakeCore());
  const main = within(screen.getByRole("main"));
  expect(main.getAllByText("LinkedIn is not connected")).toHaveLength(1);
  const lists = main.getAllByRole("list").map((list) => within(list).getAllByRole("listitem").map(({ textContent }) => textContent));
  expect(lists.map((lines) => lines.length)).toEqual([3, 3]);
  expect(lists[1]).toContain("Sends your LinkedIn sign-in anywhere. It stays on this computer.");
  expect(main.getByText("Applications still go out, with no referral and no 2-day wait.")).toBeTruthy();
  expect(main.getByText(/could still limit your account/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Read replies" })).toBeNull();
  await press(user, "Connect LinkedIn");
  expect(sent(core, "people.connect")).toEqual([{}]);
});

const days: readonly [number, string, string, string][] = [
  [0, "Applications still go out, with no referral.", "Applies at once and waits for no reply.", "No wait"],
  [1, "Applications still go out, with no referral and no 24-hour wait.", "Waits up to 24 hours for a reply before it applies, then applies anyway.", "The 24-hour wait"],
  [3, "Applications still go out, with no referral and no 3-day wait.", "Waits up to 3 days for a reply before it applies, then applies anyway.", "The 3-day wait"],
];

test.each(days)("with a wait of %i days the screen names that wait, with an account and with none", async (wait_days, line, promise, title) => {
  const core = story({ state: "off", settings: { ...choices, wait_days } });
  const { user } = await open(core);
  expect(screen.getByText(line)).toBeTruthy();
  expect(within(screen.getByRole("main")).getAllByRole("status")[0]?.textContent, "no count while LinkedIn is off").toBe("");
  expect(screen.getByText(promise)).toBeTruthy();
  await press(user, "Apply now");
  expect(screen.getByText(title)).toBeTruthy();
});

test("a job says what the app does with its application now, in the words of the Applications screen", async () => {
  const northwind = application("Forward Deployed Engineer", "Northwind Robotics", "seeking_referral");
  const halcyon = application("AI Engineer", "Halcyon Labs", "queued");
  const card = { origin: "discovered", is_sent: false, applied_at: null } as const;
  const applications = [
    { ...northwind, card: { ...northwind.card, ...card, id: "application of Northwind Robotics", resume: "writing" as const } },
    { ...halcyon, card: { ...halcyon.card, ...card, id: "application of Halcyon Labs", resume: "ready" as const, form: "filling" as const } },
  ];
  await open(story({}, fakeCore({ applications })));
  expect(await screen.findByText("Northwind Robotics · Berlin · Seeking referral · Writing the resume")).toBeTruthy();
  expect(screen.getByText("Halcyon Labs · Berlin · Queued · Applying…")).toBeTruthy();
});

test("People shows who can refer the candidate for each job, why the app picked them and what goes out when", async () => {
  noon();
  await open(story());
  const now = Date.now();
  expect(screen.getByText("4 people at 2 companies · 2 asks go out today · 1 reply waiting on you")).toBeTruthy();
  const first = within(screen.getByRole("region", { name: "Forward Deployed Engineer, Northwind Robotics" }));
  expect(first.getByText("Northwind Robotics · Berlin · Seeking referral")).toBeTruthy();
  expect(first.getByText("89")).toBeTruthy();
  expect(first.getByText(`Applies Dec 17 at ${at(now + 50 * hour)}, 2 days after the first ask`)).toBeTruthy();
  expect(cells(first.getByRole("table"))).toEqual([
    ["Rhea N. | Staff Engineer, fleet software", "Not known", "2nd", "Does the work of this job. You share a connection, so they come early.", `Invite queued | Invite at ${at(now + 2 * hour)}, the ask in its note. | Read the note`],
    ["Dev P. | Backend Engineer, payments", "Not known", "2nd", "Does the work of this job. You share a connection, so they come early.", `Invite queued | Bare invite at ${at(now + 3 * hour)}. The ask goes after the accept. | Read the invite`],
    ["Priya S. | Engineering Manager, robotics", "Not known", "3rd", "Likely the hiring manager. 3rd degree, so nearer people come first.", "Found | Not asked. 2 people a job is your setting."],
  ]);
  const second = within(screen.getByRole("region", { name: "AI Engineer, Halcyon Labs" }));
  expect(second.getByText(`Arun M. replied, so the wait ended at ${at(now - hour)}`)).toBeTruthy();
  expect(second.queryByRole("button", { name: "Apply now" })).toBeNull();
});

test("an application that goes out before its first ask counts the days from the choice of a referral", async () => {
  noon();
  const now = Date.now();
  const late = person("Rhea N.", { standing: "queued", asks: [ask({ goes_at: now + 7 * day })] });
  const core = fakeCore();
  core.referrals.hold({}, job("Forward Deployed Engineer", "Northwind Robotics", { applies_at: now + 50 * hour, people: [late] }));
  await open(core);
  expect(await screen.findByText(`Applies Dec 17 at ${at(now + 50 * hour)}, 2 days after you chose a referral`)).toBeTruthy();
});

function use(meter: MeterUse["meter"], used: number, most: number, more: Partial<MeterUse> = {}): MeterUse {
  const span = meter === "notes" ? "month" : "day";
  return { meter, windows: [{ span, used, most, usual: most, own: null }], is_paused: false, free_at: null, ...more };
}

test("the account strip shows each limit, how much is used, and when the next is free", async () => {
  noon();
  const free = Date.now() + 10 * day;
  const windows: MeterUse["windows"] = [{ span: "hour", used: 3, most: 3, usual: 3, own: null }, { span: "day", used: 6, most: 13, usual: 13, own: null }, { span: "week", used: 49, most: 50, usual: 50, own: null }];
  await open(story({ meters: [use("notes", 3, 3, { free_at: free }), use("invites", 0, 0, { windows }), use("messages", 17, 17, { free_at: Date.now() + day })] }));
  const strip = within(screen.getByRole("region", { name: "Asha Raman on LinkedIn" }));
  expect(strip.getByText("3 of 3 in 31 days · next Dec 25")).toBeTruthy();
  expect(strip.getAllByText("none left")).toHaveLength(2);
  expect(strip.getByText("6 of 13 in 24 hours · 49 of 50 in 7 days")).toBeTruthy();
  expect(strip.getByText("1 left")).toBeTruthy();
  expect(strip.getByText("17 of 17 in 24 hours · next Dec 16")).toBeTruthy();
  expect(screen.getByText(/^No invite notes left until Dec 25\b/)).toBeTruthy();
});

test("the strip says paused in place of what is left, names a day only if one is known, and says nothing of notes that are left", async () => {
  noon();
  const ends = Date.now() + 7 * day;
  await open(story({ pauses: [{ signal: "throttled", meter: null, since: 0, until: 1 }], meters: [use("notes", 2, 3, { is_paused: true, free_at: ends }), use("invites", 12, 13, { is_paused: true, free_at: ends }), use("messages", 4, 17, { is_paused: true })] }));
  const strip = within(screen.getByRole("region", { name: /^LinkedIn paused/ }));
  expect(strip.getAllByText("paused")).toHaveLength(3);
  expect(strip.queryByText(/left$/)).toBeNull();
  expect(strip.getByText("12 of 13 in 24 hours · next Dec 22")).toBeTruthy();
  expect(strip.getByText("4 of 17 in 24 hours")).toBeTruthy();
  expect(screen.queryByText(/^No invite notes left/)).toBeNull();
});

test("Apply now says what it does before it sends the application, and Keep waiting changes nothing", async () => {
  const { core, user } = await open(story());
  await press(user, "Apply now");
  expect(screen.getByText("The 2-day wait")).toBeTruthy();
  expect(screen.getByText("Nothing sent can be taken back.")).toBeTruthy();
  await press(user, "Keep waiting");
  expect(screen.queryByText("The 2-day wait")).toBeNull();
  expect(sent(core, "apply.start")).toEqual([]);
  await press(user, "Apply now");
  await user.click(screen.getAllByRole("button", { name: "Apply now" }).at(-1) as HTMLElement);
  await waitFor(() => expect(sent(core, "apply.start")).toEqual([{ id: "application of Northwind Robotics" }]));
  await press(user, "Apply now");
  await press(user, "Change the wait in Settings, Referrals");
  expect(await screen.findByRole("combobox", { name: "Wait before applying" })).toBeTruthy();
});

test("Asks shows what went out, what goes out when, and Stop this ask takes back only what did not go out", async () => {
  noon();
  const { core, user } = await open(story());
  await user.click(screen.getByRole("radio", { name: "Asks" }));
  const now = Date.now();
  expect(cells(screen.getByRole("table"))).toEqual([
    ["Rhea N. | Forward Deployed Engineer · Northwind Robotics", `Invite queued | Goes out ${at(now + 2 * hour)}`, `An invite with the ask in its note, ${note.length} of 200 characters. | Read the note`, `Invite at ${at(now + 2 * hour)}, the ask in its note. | Stop this ask`],
    ["Dev P. | Forward Deployed Engineer · Northwind Robotics", `Invite queued | Goes out ${at(now + 3 * hour)}`, "A bare invite. The ask goes out after the accept. | Read the invite", `Bare invite at ${at(now + 3 * hour)}. The ask goes after the accept. | Stop this ask`],
    ["Arun M. | AI Engineer · Halcyon Labs", `Replied, needs you | ${at(now - hour)}`, `An invite with the ask in its note, ${note.length} of 200 characters. | Read the thread`, "Write back. The app does not answer a person for you."],
  ]);
  await press(user, "Stop this ask, Rhea N.");
  await waitFor(() => expect(sent(core, "asks.stop")).toEqual([{ id: "ask-rhea" }]));
  expect(await screen.findByText("You stopped this ask.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Stop this ask, Rhea N." })).toBeNull();
});

test("the search, the company and the state each narrow the people", async () => {
  const { user } = await open(story());
  const names = () => screen.queryAllByRole("rowheader").map((cell) => cell.firstElementChild?.textContent);
  await user.type(screen.getByRole("searchbox", { name: "Search people by name or role" }), "engineering manager");
  expect(names()).toEqual(["Priya S."]);
  await user.clear(screen.getByRole("searchbox", { name: "Search people by name or role" }));
  await user.selectOptions(screen.getByRole("combobox", { name: /^Company/ }), "Halcyon Labs");
  expect(names()).toEqual(["Arun M."]);
  await user.selectOptions(screen.getByRole("combobox", { name: /^Company/ }), "All 2");
  await user.selectOptions(screen.getByRole("combobox", { name: /^State/ }), "Waiting on them");
  expect(names()).toEqual(["Rhea N.", "Dev P."]);
  await user.selectOptions(screen.getByRole("combobox", { name: /^State/ }), "Finished");
  expect(names()).toEqual([]);
  expect(screen.getByText("No match here.")).toBeTruthy();
});

test("an ask opens with the exact words that went out, what happened since, and the person's page", async () => {
  noon();
  const { core, user } = await open(story());
  await press(user, "Read the thread, Arun M.");
  const dialog = within(screen.getByRole("dialog", { name: "Referral ask" }));
  const [cards, history] = dialog.getAllByRole("list").map((list) => within(list).getAllByRole("listitem").map(({ textContent }) => textContent));
  expect(cards).toEqual([expect.stringMatching(`^Invite note.*${note.length} of 200 characters${note}`), expect.stringMatching(`^More detail, after they accepted.*${more}`)]);
  expect(history?.map((line) => line?.split(/ {2}|(?=Read back|The app|Their words|Dec |\d+:\d\d)/)[0])).toEqual(["Found on the people search at Halcyon Labs", "Invite sent with the note", "They accepted", "Message sent", 'They replied: "Happy to refer you."', "The wait ended, and the application went on"]);
  expect(dialog.getByText("The reply is yours to write")).toBeTruthy();
  await user.click(dialog.getByRole("button", { name: "Open on LinkedIn" }));
  expect(sent(core, "app.open_external")).toEqual([{ url: "https://people.example/in/arun-m-/" }]);
  await user.click(dialog.getByRole("button", { name: "Never ask this person again" }));
  await waitFor(() => expect(sent(core, "contacts.never_ask")).toEqual([{ id: "arun-m-" }]));
  await waitFor(() => expect(screen.queryByRole("button", { name: "Never ask this person again" })).toBeNull());
  await user.click(dialog.getByRole("button", { name: "Close" }));
  await press(user, "More: archived people, people you never want asked");
  expect(within(screen.getByRole("region", { name: "People you never want asked" })).getByRole("listitem").textContent).toBe("Arun M. AI Engineer · Halcyon Labs");
});

test("a queued ask opens with the exact words that will go out, and the candidate stops it from there", async () => {
  noon();
  const { core, user } = await open(story());
  await press(user, "Read the note, Rhea N.");
  const dialog = within(screen.getByRole("dialog", { name: "Referral ask" }));
  expect(dialog.queryByRole("region", { name: "The exact words that went out" })).toBeNull();
  const words = within(dialog.getByRole("region", { name: "The exact words that will go out" }));
  expect(words.getAllByRole("listitem")).toHaveLength(1);
  expect(words.getByRole("blockquote").textContent).toBe(note);
  expect(words.getByText(`not sent yet · ${note.length} of 200 characters`)).toBeTruthy();
  expect(dialog.getByText("It has not gone out")).toBeTruthy();
  await user.click(dialog.getByRole("button", { name: "Stop this ask" }));
  await waitFor(() => expect(sent(core, "asks.stop")).toEqual([{ id: "ask-rhea" }]));
});

test("each ask says which note of the month it took, why it has none, and where its words come from", async () => {
  noon();
  const core = fakeCore();
  const now = Date.now();
  const out = { state: "sent", sent_at: now - 7 * day, settled_at: now - 7 * day } as const;
  const people = [
    person("Mira K.", { standing: "invite_sent", asks: [ask({ ...out, text: note, spent_notes: 3 })] }),
    person("Jonas B.", { standing: "invite_sent", asks: [ask({ ...out, text: "", spent_notes: 3 })] }),
    person("Omar S.", { standing: "invite_sent", asks: [ask({ ...out, text: "" })] }),
    person("Rhea N.", { standing: "queued", asks: [ask({ text: note, goes_at: now + hour, spent_notes: 1 })] }),
    person("Dev P.", { standing: "queued", asks: [ask({ text: "", goes_at: now + hour, spent_notes: 1 })] }),
    person("Lena F.", { standing: "message_sent", asks: [ask({ ...out, kind: "message", text: more })] }),
  ];
  core.referrals.hold({}, job("Backend Engineer", "Lumen Health", { people }));
  const { user } = await open(core);
  expect(screen.getByText(`Invite at ${at(now + hour)}, the ask in its note. It takes the last note this month.`)).toBeTruthy();
  expect(screen.getByText(`Bare invite at ${at(now + hour)}. No note left, so the ask goes after the accept.`)).toBeTruthy();
  const facts = "Every fact in it is on your resume.";
  const follows = (name: string) => `The ask goes out as a message once ${name} accepts, with no 200-character limit.`;
  for (const [button, text, line] of [
    ["Read the note, Mira K.", note, `The last note for the month, 3 of 3. ${facts}`],
    ["Read the invite, Jonas B.", "No note. 3 of 3 for the month had gone out by Dec 8.", follows("Jonas B.")],
    ["Read the invite, Omar S.", "No note.", follows("Omar S.")],
    ["Read the note, Rhea N.", note, `The last note for the month, 1 of 1. ${facts}`],
    ["Read the invite, Dev P.", "No note. 1 of 1 for the month go out before it.", follows("Dev P.")],
    ["Read the message, Lena F.", more, "The opener comes from a pool. No other profile was read to write it."],
  ] as const) {
    await press(user, button);
    const card = within(screen.getByRole("dialog", { name: "Referral ask" })).getAllByRole("listitem")[0] as HTMLElement;
    expect(within(card).getByRole("blockquote").textContent, button).toBe(text);
    expect(card.lastElementChild?.textContent, button).toBe(line);
    await user.keyboard("{Escape}");
  }
});

test("a long name stays in its column, and in Arabic a name keeps its full stop at its end", async () => {
  const { user } = await open(story({}, fakeCore({ settings: { language: "ar" } })));
  const names = () => screen.getAllByText("Rhea N.").map((name) => [name.tagName, name.closest(".wrap-anywhere") !== null]);
  await screen.findAllByRole("table");
  expect(names()).toEqual([["BDI", true]]);
  expect(screen.getByText("Staff Engineer, fleet software").tagName).toBe("BDI");
  expect(screen.getByText("Forward Deployed Engineer").tagName).toBe("BDI");
  await user.click(screen.getAllByRole("radio")[1] as HTMLElement);
  expect(names()).toEqual([["BDI", true]]);
  expect(screen.getAllByText("Forward Deployed Engineer · Northwind Robotics")[0]?.tagName).toBe("BDI");
  await user.click(within(screen.getByRole("table")).getAllByRole("button")[0] as HTMLElement);
  await screen.findByRole("dialog");
  expect(names()).toEqual([["BDI", true], ["BDI", true]]);
});

test("only the candidate takes back an invite that went out: the button opens the site's own list", async () => {
  const core = fakeCore();
  const jonas = person("Jonas B.", { standing: "invite_sent", asks: [ask({ text: "", state: "sent", sent_at: Date.now() - day, settled_at: Date.now() - day })] });
  core.referrals.hold({}, job("Platform Engineer", "Brightpath", { people: [jonas] }));
  const { user } = await open(core);
  await press(user, "Read the invite, Jonas B.");
  expect(screen.getByText("Taking it back is yours to do, in LinkedIn")).toBeTruthy();
  expect(screen.queryByRole("button", { name: /^Stop this ask/ })).toBeNull();
  await press(user, "Withdraw it in LinkedIn");
  expect(sent(core, "app.open_external")).toEqual([{ url: "https://www.linkedin.com/mynetwork/invitation-manager/sent/" }]);
});

const reasons: Readonly<Record<NotAsked, string>> = {
  never: "You never want them asked.",
  stopped: "You stopped this ask.",
  already_invited: "You had invited them yourself.",
  asks_for_email: "LinkedIn asks for their email address, so nothing went out.",
  no_invite: "LinkedIn offers no invite to them, so nothing went out.",
  person_gone: "Their page is gone from LinkedIn, so nothing went out.",
  already_connected: "You are connected already, so no invite went out.",
  not_connected: "LinkedIn takes no message to them, so nothing went out.",
  another_name: "Their LinkedIn profile has another name now, so nothing went out.",
  profile_moved: "Their LinkedIn profile moved to another address, so nothing went out.",
  text_changed: "The text in the chat on LinkedIn changed, so nothing went out.",
  wrong_chat: "The app could not be sure that the chat on LinkedIn was with them alone, so nothing went out.",
  draft_in_the_way: "A message of yours to them waits unsent. The app left it alone and sent nothing.",
  not_there: "It never showed on LinkedIn, so nothing went out.",
};
const steps: Readonly<Record<PersonStanding, RegExp>> = {
  found: /^Not asked\. 2 people a job is your setting\.$/,
  queued: /^Goes out once the limits allow it\.$/,
  paused: /^Paused until /,
  checking: /^The app looks for it on LinkedIn\.$/,
  invite_sent: /^The app reads for an answer every 6 hours\. Archived /,
  message_sent: /^The app reads for an answer every 6 hours\. Archived /,
  no_reply: /^The app reads for an answer every 6 hours\. Archived /,
  accepted: /^The ask went out in the note\./,
  replied: /^Write back\./,
  referred: /^Nothing left to do\.$/,
  declined: /^They said no\./,
  not_confirmed: /3 times and found nothing\. It never sends an ask twice\.$/,
};

test("every person says why the app did not ask them, or what comes next", async () => {
  const core = fakeCore();
  const why = Object.keys(reasons).map((not_asked) => person(not_asked, { not_asked: not_asked as NotAsked }));
  const standings = Object.keys(steps).map((standing) => person(standing, { standing: standing as PersonStanding, asks: standing === "queued" ? [ask()] : [] }));
  core.referrals.hold({}, job("Backend Engineer", "Lumen Health", { people: [...why, ...standings.filter(({ standing }) => standing !== "paused")] }));
  await open(core);
  const said = new Map(cells(screen.getByRole("table")).map(([name = "", , , , last = ""]) => [name.split(" | ")[0], last.split(" | ")[1]]));
  for (const [name, words] of Object.entries(reasons)) expect(said.get(name), name).toBe(words);
  for (const [name, words] of Object.entries(steps)) if (name !== "paused") expect(said.get(name), name).toMatch(words);
});

const the8th = Date.UTC(2027, 0, 8, 12);
const the9th = Date.UTC(2027, 0, 9, 12);

function limits(...on: readonly LimitOn[]): Partial<PeopleAccount> {
  const pauses = on.map((meter): SitePause => ({ signal: "limit", meter, since: 0, until: meter === "searches" ? the8th : the9th }));
  return { pauses, next_search_at: on.includes("searches") ? the8th : null };
}

test.each([
  [["invites"], /^LinkedIn showed a limit, seen .*\. Invites are paused until Jan 9\b[^.]*\. Applications keep going out\.$/, "Free account · no more invites"],
  [["messages"], /^LinkedIn showed a limit, seen .*\. Messages are paused until Jan 9\b[^.]*\. Applications keep going out\.$/, "Free account · no more messages"],
  [["searches"], /^LinkedIn showed a limit, seen .*\. The app looks for no new people until Jan 8\b[^.]*\. Applications keep going out\.$/, "Free account · no more people searches"],
  [["invites", "searches"], /^LinkedIn showed a limit, seen .*\. Invites are paused until Jan 9\b[^.]*\. The app looks for no new people until Jan 8\b[^.]*\. Applications keep going out\.$/, "Free account · no more invites · no more people searches"],
] as const)("a limit on %s says what stopped and until when, and the rest goes on", async (on, banner, line) => {
  await open(story(limits(...on)));
  expect(screen.getByRole("alert").querySelector("p")?.textContent).toMatch(banner);
  expect(screen.getByText(line)).toBeTruthy();
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Read replies" }).disabled).toBe(false);
  const stopsFind = on.some((meter) => meter === "searches");
  const finds = screen.getAllByRole<HTMLButtonElement>("button", { name: /^Find 10 more people/ });
  for (const find of finds) expect(find.disabled).toBe(stopsFind);
  expect(screen.queryAllByText(/^Next search: Jan 8\b/)).toHaveLength(stopsFind ? finds.length : 0);
});

const over: readonly [LimitOn, string][] = [
  ["invites", "Invites go on once the app can read LinkedIn."],
  ["messages", "Messages go on once the app can read LinkedIn."],
  ["searches", "The app looks for new people once it can read LinkedIn."],
];

test.each(over)("R12.7: a limit on %s whose time is over names no time, and its work waits until the app has read the site", async (meter, goesOn) => {
  const core = fakeCore();
  const rhea = person("Rhea N.", { standing: "queued", asks: [ask()] });
  const arun = person("Arun M.", { standing: "accepted", asks: [ask({ kind: "message" })] });
  core.referrals.hold({ pauses: [{ signal: "limit", meter, since: 0, until: 1 }] }, job("AI Engineer", "Halcyon Labs", { people: [rhea, arun] }));
  await open(core);
  expect(screen.getByRole("alert").querySelector("p")?.textContent).toMatch(new RegExp(`^LinkedIn showed a limit, seen [^.]*\\. ${goesOn.replace(".", "\\.")} Applications keep going out\\.$`));
  expect(screen.getByRole<HTMLButtonElement>("button", { name: /^Find 10 more people/ }).disabled).toBe(meter === "searches");
  const steps = cells(screen.getByRole("table")).map((row) => row.at(-1)?.split(" | ")[1]);
  const soon = "Goes out once the limits allow it.";
  expect(steps).toEqual([meter === "invites" ? goesOn : soon, meter === "messages" ? goesOn : soon]);
});

test("with the app's own limit on searches spent, each Find button is off and says when the next search is", async () => {
  const core = story({ next_search_at: the9th });
  await open(core);
  expect(screen.queryByRole("alert")).toBeNull();
  const finds = screen.getAllByRole<HTMLButtonElement>("button", { name: /^Find 10 more people/ });
  for (const find of finds) expect(find.disabled).toBe(true);
  expect(screen.getAllByText(/^Next search: Jan 9\b/)).toHaveLength(finds.length);
  core.referrals.change({ next_search_at: null });
  await tell({ type: "people.changed" });
  await waitFor(() => expect(screen.queryByText(/^Next search/)).toBeNull());
  for (const find of screen.getAllByRole<HTMLButtonElement>("button", { name: /^Find 10 more people/ })) expect(find.disabled).toBe(false);
});

test("a signed-out account shows no time for the next search", async () => {
  await open(story({ state: "signed_out", next_search_at: the9th }));
  expect(screen.getAllByRole("button", { name: /^Find 10 more people/ }).length).toBeGreaterThan(0);
  expect(screen.queryByText(/^Next search/)).toBeNull();
});

test("a pause with its time over names no time on the account", async () => {
  await open(story({ pauses: [{ signal: "throttled", meter: null, since: 0, until: 1 }] }));
  expect(screen.getByText("LinkedIn paused until the app can read it")).toBeTruthy();
});

test("a hidden limit stays hidden when another one ends, and a new one shows", async () => {
  const on = (meter: LimitOn, since: number): SitePause => ({ signal: "limit", meter, since, until: the9th });
  const core = story({ pauses: [on("invites", 1), on("searches", 2)], next_search_at: the9th });
  const { user } = await open(core);
  await user.click(within(screen.getByRole("alert")).getAllByRole("button").at(-1) as HTMLElement);
  expect(screen.queryByRole("alert")).toBeNull();
  core.referrals.change({ pauses: [on("invites", 1)], next_search_at: null });
  await tell({ type: "people.changed" });
  await waitFor(() => expect(screen.queryByText(/^Next search/)).toBeNull());
  expect(screen.queryByRole("alert")).toBeNull();
  core.referrals.change({ pauses: [on("invites", 1), on("messages", 3)] });
  await tell({ type: "people.changed" });
  expect((await screen.findByRole("alert")).textContent).toMatch(/Messages are paused until/);
});

const stops: readonly [string, Partial<PeopleAccount>, RegExp, RegExp, [string, string] | undefined][] = [
  ["signed out", { state: "signed_out" }, /^LinkedIn signed you out, seen .*2 asks wait, and applications still go out after their wait\.$/, /^Paused since .* It goes out about 20 minutes after you sign in again\.$/, ["Sign in to LinkedIn", "people.connect"]],
  ["a check for humans", { state: "checkpoint" }, /^LinkedIn wants to check that it is you, seen .*Only you can do that check\./, /^Paused until you do the check of LinkedIn\.$/, ["Open the check", "people.connect"]],
  ["after the check", { state: "to_continue" }, /^LinkedIn works again after the check\./, /^Paused until you press Continue sending\.$/, ["Continue sending", "people.resume"]],
  ["throttled", { pauses: [{ signal: "throttled", meter: null, since: 0, until: the9th }], next_search_at: the9th }, /^LinkedIn asked the app to slow down, .*is paused until Jan 9\b/, /^Paused until Jan 9\b/, undefined],
  ["throttled, with the time over and the site not read yet", { pauses: [{ signal: "throttled", meter: null, since: 0, until: 1 }] }, /^LinkedIn asked the app to slow down, [^.]*\. That pause is over\. The app goes on once it can read LinkedIn\. Applications keep going out\.$/, /^Paused until the app can read LinkedIn\.$/, undefined],
  ["restricted", { pauses: [{ signal: "restricted", meter: null, since: 0, until: the9th }], next_search_at: the9th }, /^LinkedIn limited your account, .*is paused until Jan 9\b.*sends invites again, at most 13 a day\. Applications keep going out\.$/, /^Paused until Jan 9\b/, undefined],
  ["restricted for good", { pauses: [{ signal: "restricted", meter: null, since: 0, until: null }] }, /names no end, so the app does nothing more there\./, /^Paused\. LinkedIn limits your account for good\.$/, undefined],
];

test.each(stops)("%s: every screen says what stopped the asks, each ask says how long, and only the candidate acts", async (_, account, banner, row, act) => {
  const core = story(account);
  for (const name of ["Rhea N.", "Dev P."]) core.referrals.stand(name, "paused");
  const { user } = await open(core);
  expect(screen.getByRole("alert").querySelector("p")?.textContent).toMatch(banner);
  expect(cells(screen.getAllByRole("table")[0] as HTMLElement)[0]?.at(-1)?.split(" | ")[1]).toMatch(row);
  expect(screen.getByRole<HTMLButtonElement>("button", { name: "Read replies" }).disabled).toBe(true);
  for (const find of screen.getAllByRole<HTMLButtonElement>("button", { name: /^Find 10 more people/ })) expect(find.disabled).toBe(true);
  expect(within(screen.getByRole("alert")).queryByRole("button", { name: "Show details" })).toBeNull();
  if (act === undefined) return;
  await press(user, act[0]);
  expect(sent(core, act[1])).toEqual([{}]);
});

test("the banner shows on every screen, Show details opens Referrals, and a new stop shows again after the user hides one", async () => {
  const core = story({ state: "signed_out", state_since: 1 });
  const { user } = await launch(core);
  await press(user, "Show details");
  expect(await screen.findByRole("heading", { name: "Referrals", level: 1 })).toBeTruthy();
  await user.click(within(screen.getByRole("alert")).getAllByRole("button").at(-1) as HTMLElement);
  expect(screen.queryByRole("alert")).toBeNull();
  core.referrals.change({ state: "checkpoint", state_since: 2 });
  await tell({ type: "people.changed" });
  expect((await screen.findByRole("alert")).textContent).toMatch(/^LinkedIn wants to check that it is you/);
});

test("the screen follows the work: a new reply shows at once with the sidebar's number, and a run's progress asks nothing", async () => {
  const core = fakeCore();
  core.referrals.hold({}, job("Backend Engineer", "Lumen Health", { people: [person("Mira J.", { standing: "invite_sent" })] }));
  await open(core);
  const before = sent(core, "referrals.list").length;
  await tell({ type: "operation.changed", id: "1", kind: "people_read", state: "running", progress: 0.5, progress_note: null, error_code: null });
  expect(sent(core, "referrals.list")).toHaveLength(before);
  core.referrals.stand("Mira J.", "replied");
  await tell({ type: "people.changed" });
  expect(await screen.findByText("Replied, needs you")).toBeTruthy();
  expect(screen.getByRole("button", { name: "Referrals" }).textContent).toBe("Referrals1");
});

test("Find more people looks once, and a job with nobody says so", async () => {
  const core = fakeCore();
  core.referrals.hold({}, job("Backend Engineer", "Lumen Health"), job("Data Engineer", "Corvid Labs", { is_searched: false }));
  const { user } = await open(core);
  expect(screen.getByText("The app found nobody at Lumen Health.")).toBeTruthy();
  expect(screen.getByText("The app has not looked for people at Corvid Labs yet.")).toBeTruthy();
  await press(user, "Find 10 more people at Lumen Health");
  expect((await screen.findByRole<HTMLButtonElement>("button", { name: "Looking for people at Lumen Health" })).disabled).toBe(true);
  expect(sent(core, "referrals.discover")).toEqual([{ id: "application of Lumen Health" }]);
});

function unclear(title: string, company: string) {
  const companies = [
    { handle: "kelpie-pay", name: "Kelpie Pay", about: "Payments, Berlin" },
    { handle: "kelpie-pay-india", name: "Kelpie Pay", about: "Payments, Bengaluru" },
  ];
  return job(title, company, { is_searched: false, companies });
}

test("R12.13: with 2 companies of the employer's name the app asks which one it is, and 1 click answers", async () => {
  const core = fakeCore();
  core.referrals.hold({}, unclear("Backend Engineer", "Kelpie Pay"), job("Data Engineer", "Corvid Labs"));
  const { user } = await open(core);
  expect(screen.getByRole("button", { name: "Referrals" }).textContent).toBe("Referrals1");
  const group = screen.getByRole("region", { name: "Backend Engineer, Kelpie Pay" });
  const question = within(group).getByRole("region", { name: "Which company is Kelpie Pay on LinkedIn?" });
  const answers = within(question).getAllByRole("button").map(({ textContent }) => textContent);
  expect(answers).toEqual(["Kelpie PayPayments, Berlin", "Kelpie PayPayments, Bengaluru", "None of these"]);
  expect(screen.queryByRole("button", { name: "Find 10 more people at Kelpie Pay" })).toBeNull();
  await user.click(within(question).getByRole("button", { name: /Bengaluru/ }));
  expect(await screen.findByRole("button", { name: "Looking for people at Kelpie Pay" })).toBeTruthy();
  expect(sent(core, "referrals.resolve_company")).toEqual([{ id: "application of Kelpie Pay", handle: "kelpie-pay-india" }]);
  expect(within(group).queryByRole("region")).toBeNull();
  expect(screen.getByRole("button", { name: "Referrals" }).textContent).toBe("Referrals");
});

test("R12.13: None of these says that the app found nobody, and an answer the core refuses stays open", async () => {
  const core = fakeCore();
  core.referrals.hold({}, unclear("Backend Engineer", "Kelpie Pay"));
  core.refusals.set("referrals.resolve_company", { code: "store_failed", detail: "the file is broken" });
  const { user } = await open(core);
  await press(user, "None of these");
  expect(await screen.findByText("Your choice was not saved")).toBeTruthy();
  core.refusals.delete("referrals.resolve_company");
  await press(user, "None of these");
  expect(await screen.findByText("The app found nobody at Kelpie Pay.")).toBeTruthy();
  const none = { id: "application of Kelpie Pay", handle: null };
  expect(sent(core, "referrals.resolve_company")).toEqual([none, none]);
});

test("the same question for 2 jobs of 1 employer counts once, and it is what waits on the candidate", async () => {
  const core = fakeCore();
  core.referrals.hold({}, unclear("Backend Engineer", "Kelpie Pay"), unclear("Data Engineer", "Kelpie Pay"), job("AI Engineer", "Corvid Labs"));
  const { user } = await open(core);
  expect(screen.getByRole("button", { name: "Referrals" }).textContent).toBe("Referrals1");
  await user.selectOptions(screen.getByRole("combobox", { name: /^State/ }), "Waiting on you");
  const groups = screen.getAllByRole("heading", { level: 2 }).map(({ textContent }) => textContent);
  expect(groups).toEqual(["Backend Engineer", "Data Engineer"]);
  await user.selectOptions(screen.getByRole("combobox", { name: /^State/ }), "Waiting on them");
  expect(screen.queryByRole("heading", { level: 2 })).toBeNull();
});

test("an act the core refuses says why, and the next one that works takes the words away", async () => {
  const core = story();
  core.refusals.set("contacts.sync", { code: "people_paused", detail: "the site is paused" });
  const { user } = await open(core);
  await press(user, "Read replies");
  expect(await screen.findByText("The replies were not read")).toBeTruthy();
  core.refusals.delete("contacts.sync");
  await press(user, "Read replies");
  expect((await screen.findByRole<HTMLButtonElement>("button", { name: "Reading replies" })).disabled).toBe(true);
  expect(screen.queryByText("The replies were not read")).toBeNull();
});

test("while the app reads the list, the screen says neither that nobody was found nor that it failed", async () => {
  const core = story();
  const answer = hold(core, "referrals.list");
  await open(core);
  const main = screen.getByRole("main");
  expect(main.getAttribute("aria-busy")).toBe("true");
  expect(main.textContent).toBe("Referrals");
  answer();
  expect(await screen.findByRole("region", { name: "AI Engineer, Halcyon Labs" })).toBeTruthy();
  expect(main.getAttribute("aria-busy")).toBe("false");
});

test("a list the app can't read says why, and Try again reads it", async () => {
  const core = story();
  core.refusals.set("referrals.list", { code: "store_failed", detail: "the file is broken" });
  const { user } = await open(core);
  expect(screen.getByText("Your referrals did not open")).toBeTruthy();
  core.refusals.delete("referrals.list");
  await press(user, "Try again");
  expect(await screen.findByRole("region", { name: "AI Engineer, Halcyon Labs" })).toBeTruthy();
});

test("with an account and nobody found, the screen leads to Discover", async () => {
  const core = fakeCore();
  core.referrals.hold({});
  const { user } = await open(core);
  expect(screen.getByText("nobody yet")).toBeTruthy();
  await press(user, "Open Discover");
  expect(await screen.findByRole("heading", { name: "Discover", level: 1 })).toBeTruthy();
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on the company question in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  core.referrals.hold({}, unclear("Backend Engineer", "Kelpie Pay"));
  await open(core);
  expect(await screen.findByRole("heading", { level: 3 })).toBeTruthy();
  expect(await violations()).toEqual([]);
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on Referrals, its asks and an ask in %s", async (language) => {
  const { user } = await open(story({ state: "signed_out" }, fakeCore({ settings: { language } })));
  await screen.findAllByRole("table");
  expect(await violations()).toEqual([]);
  await user.click(within(screen.getAllByRole("table")[0] as HTMLElement).getAllByRole("button")[0] as HTMLElement);
  await screen.findByRole("dialog");
  expect(await violations()).toEqual([]);
  await user.keyboard("{Escape}");
  await user.click(screen.getAllByRole("radio")[1] as HTMLElement);
  expect(await violations()).toEqual([]);
});
