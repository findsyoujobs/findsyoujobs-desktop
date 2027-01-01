/** @vitest-environment jsdom */
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
import { eventChannel } from "../api/types";
import { violations } from "../tests/axe";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openSettings } from "../tests/fakes";

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer, { shouldMockEvents: true });
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openSettings(user);
  await user.click(screen.getByRole("button", { name: "Applicant details" }));
  const details = within(await screen.findByRole("region", { name: "Applicant details" }));
  return { core, user, details };
}

function saves(core: FakeCore): unknown[] {
  return core.sent.filter(({ name }) => name === "applicant.save").map(({ input }) => input);
}

afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("a field the user left empty shows what their resume says, and each change is saved with the rest", async () => {
  const { core, user, details } = await launch();
  const first = await details.findByRole<HTMLInputElement>("textbox", { name: "First name" });
  expect([first.value, first.placeholder]).toEqual(["", "Asha"]);
  await user.click(first);
  await user.tab();
  expect(saves(core)).toEqual([]);
  await user.type(details.getByRole("textbox", { name: "City" }), "Pune{Enter}");
  await user.selectOptions(details.getByRole("combobox", { name: "Country" }), "India");
  await waitFor(() => expect(core.applying.facts()).toMatchObject({ city: "Pune", country: "IN", first_name: "" }));
});

test("the user says where they may work, 1 country at a time", async () => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "Add a country" }), "Germany");
  await user.selectOptions(await details.findByRole("combobox", { name: "Germany" }), "Only with a visa from the employer");
  await waitFor(() => expect(core.applying.facts().work_rights).toEqual([{ country: "DE", right: "sponsorship_now" }]));
  await user.click(details.getByRole("button", { name: "Remove Germany" }));
  await waitFor(() => expect(core.applying.facts().work_rights).toEqual([]));
});

test("a new country starts with no answer, and its row says so until the user picks one", async () => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "Add a country" }), "Germany");
  const germany = await details.findByRole<HTMLSelectElement>("combobox", { name: "Germany" });
  expect(germany.selectedOptions[0]?.textContent).toBe("Pick an answer");
  const line = "No answer yet. Pick one, or the app asks you when a form needs it.";
  expect(details.getByText(line).id).toBe(germany.getAttribute("aria-describedby"));
  await waitFor(() => expect(core.applying.facts().work_rights).toEqual([{ country: "DE", right: null }]));
  await user.selectOptions(germany, "For any employer, with no visa from one");
  await waitFor(() => expect(core.applying.facts().work_rights).toEqual([{ country: "DE", right: "unrestricted" }]));
  expect(details.queryByText(line)).toBeNull();
});

test.each([
  ["After a notice period", { type: "working", days: null }, "days of notice", "How many days? Type the number, or the app asks you when a form needs it.", "60", { type: "working", days: 60 }],
  ["I gave notice already", { type: "serving", last_day: null }, "My last day", "Which day? Type the date, or the app asks you when a form needs it.", "2027-01-31", { type: "serving", last_day: "2027-01-31" }],
])("%s is kept at once, and asks for the rest until the user types it", async (choice, unsaid, name, line, typed, said) => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "When you can start" }), choice);
  await waitFor(() => expect(core.applying.facts().notice).toEqual(unsaid));
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.click(screen.getByRole("button", { name: "Applicant details" }));
  const again = within(await screen.findByRole("region", { name: "Applicant details" }));
  const pick = () => again.getByRole<HTMLSelectElement>("combobox", { name: "When you can start" });
  expect(pick().selectedOptions[0]?.textContent).toBe(choice);
  expect(again.getByLabelText(name).getAttribute("aria-describedby")).toBe(again.getByText(line).id);
  expect(await violations()).toEqual([]);

  await user.type(again.getByLabelText(name), typed);
  await user.tab();
  await waitFor(() => expect(core.applying.facts().notice).toEqual(said));
  expect(again.queryByText(line)).toBeNull();
  await user.clear(again.getByLabelText(name));
  await user.tab();
  await waitFor(() => expect(core.applying.facts().notice).toEqual(unsaid));
  expect(again.getByText(line)).toBeTruthy();

  await user.selectOptions(pick(), "At once");
  await waitFor(() => expect(core.applying.facts().notice).toEqual({ type: "available" }));
  await user.selectOptions(pick(), "Not said");
  await waitFor(() => expect(core.applying.facts().notice).toBeNull());
});

test.each(["-1", "731", "1.5"])("%s days of notice is not saved, and the field says which numbers are", async (typed) => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "When you can start" }), "After a notice period");
  const days = await details.findByLabelText<HTMLInputElement>("days of notice");
  await user.type(days, typed);
  await user.tab();
  await waitFor(() => expect(details.getByRole("alert").textContent).toBe("Not saved. Type a whole number of days, 730 at most."));
  expect([days.value, days.getAttribute("aria-describedby")]).toEqual([typed, details.getByRole("alert").id]);
  expect(core.applying.facts().notice).toEqual({ type: "working", days: null });
  expect(details.queryByText("Saved as you change it")).toBeNull();
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.click(screen.getByRole("button", { name: "Applicant details" }));
  const again = within(await screen.findByRole("region", { name: "Applicant details" }));
  const kept = again.getByLabelText<HTMLInputElement>("days of notice");
  expect([kept.value, kept.getAttribute("aria-invalid")]).toEqual([typed, "true"]);
  await user.clear(kept);
  await user.type(again.getByLabelText("days of notice"), "30");
  await user.tab();
  await waitFor(() => expect(core.applying.facts().notice).toEqual({ type: "working", days: 30 }));
  expect(again.queryByRole("alert")).toBeNull();
  expect(again.getByText("Saved as you change it")).toBeTruthy();
});

test("a day the browser could not read asks again, and an empty one then counts as not said", async () => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "When you can start" }), "I gave notice already");
  await waitFor(() => expect(core.applying.facts().notice).toEqual({ type: "serving", last_day: null }));
  const half = vi.spyOn(HTMLInputElement.prototype, "checkValidity").mockReturnValue(false);
  await user.click(details.getByLabelText("My last day"));
  await user.tab();
  half.mockRestore();
  const line = "Which day? Type the date, or the app asks you when a form needs it.";
  expect(details.getByRole("alert").textContent).toBe(`Not saved. ${line}`);
  await user.click(details.getByLabelText("My last day"));
  await user.tab();
  await waitFor(() => expect(details.queryByRole("alert")).toBeNull());
  expect(details.getByText(line)).toBeTruthy();
});

test("the pay now is in the currency of the country the user lives in", async () => {
  const { core, user, details } = await launch(fakeCore({ settings: { country: "IN" } }));
  await user.type(await details.findByRole("textbox", { name: "Your pay now, a year" }), "18,00,000{Enter}");
  await waitFor(() => expect(core.applying.facts().current_pay).toEqual({ amount: 1_800_000, currency: "INR" }));
});

test("R11.47: a candidate with no job now has a pay of 0", async () => {
  const { core, user, details } = await launch(fakeCore({ settings: { country: "IN" } }));
  const pay = await details.findByRole<HTMLInputElement>("textbox", { name: "Your pay now, a year" });
  await user.type(pay, "0{Enter}");
  await waitFor(() => expect(core.applying.facts().current_pay).toEqual({ amount: 0, currency: "INR" }));
  expect(details.queryByRole("alert")).toBeNull();
  expect(details.getByRole<HTMLInputElement>("textbox", { name: "Your pay now, a year" }).value).toBe("0");
});

test("a change that does not save says so, and saves again on request", async () => {
  const { core, user, details } = await launch();
  core.refusals.set("applicant.save", { code: "store_failed", detail: "the disk is full" });
  await user.type(await details.findByRole("textbox", { name: "Email" }), "asha@example.com{Enter}");
  const alert = within(await details.findByRole("alert"));
  expect(alert.getByText("Your applicant details did not save")).toBeTruthy();
  expect(details.queryByText("Saved as you change it")).toBeNull();
  core.refusals.clear();
  await user.click(alert.getByRole("button", { name: "Save again" }));
  await waitFor(() => expect(core.applying.facts().email).toBe("asha@example.com"));
  await waitFor(() => expect(details.queryByRole("alert")).toBeNull());
  expect(details.getByText("Saved as you change it")).toBeTruthy();
});

test("an email the core refuses stays as typed, with the reason beside it, until the user puts it right", async () => {
  const { core, user, details } = await launch();
  const refused = { code: "email_invalid", detail: "the email is not 1 address" };
  const reason = "Not saved. This is not a full email address. Type one such as asha@example.com.";
  const email = () => details.getByRole<HTMLInputElement>("textbox", { name: "Email" });
  await details.findByRole("textbox", { name: "Email" });
  core.refusals.set("applicant.save", refused);
  await user.type(email(), "not an email{Enter}");
  await waitFor(() => expect(details.getByRole("alert").textContent).toBe(reason));
  expect(email().value).toBe("not an email");
  expect(email().getAttribute("aria-invalid")).toBe("true");
  expect(email().getAttribute("aria-describedby")).toBe(details.getByRole("alert").id);
  expect(details.queryByText("Saved as you change it")).toBeNull();
  expect(await violations()).toEqual([]);

  core.refusals.clear();
  await user.type(details.getByRole("textbox", { name: "City" }), "Pune{Enter}");
  await waitFor(() => expect(core.applying.facts()).toMatchObject({ city: "Pune", email: "" }));
  await user.click(screen.getByRole("button", { name: "General" }));
  await user.click(screen.getByRole("button", { name: "Applicant details" }));
  const again = within(await screen.findByRole("region", { name: "Applicant details" }));
  expect(again.getByRole<HTMLInputElement>("textbox", { name: "Email" }).value).toBe("not an email");
  expect(again.getByRole("alert").textContent).toBe(reason);

  await user.clear(again.getByRole("textbox", { name: "Email" }));
  await user.type(again.getByRole("textbox", { name: "Email" }), "asha@example.com{Enter}");
  await waitFor(() => expect(core.applying.facts().email).toBe("asha@example.com"));
  await waitFor(() => expect(again.queryByRole("alert")).toBeNull());
  const saved = again.getByRole("textbox", { name: "Email" });
  expect([saved.getAttribute("aria-invalid"), saved.getAttribute("aria-describedby")]).toEqual(["false", null]);
  expect(again.getByText("Saved as you change it")).toBeTruthy();
});

test.each([
  ["Phone, with its country code", "12", "phone_invalid", "Not saved. This is not a full phone number. Type 1 number with its country code, such as +91 98765 43210."],
  ["LinkedIn", "my linkedin", "not_a_web_link", "Not saved. This is not a link to a web page. Copy it from your browser's address bar."],
  ["GitHub", "my github", "not_a_web_link", "Not saved. This is not a link to a web page. Copy it from your browser's address bar."],
  ["Website", "my site", "not_a_web_link", "Not saved. This is not a link to a web page. Copy it from your browser's address bar."],
])("the core refuses %s %s, which stays as typed with the reason beside it", async (name, typed, code, reason) => {
  const { core, user, details } = await launch();
  core.refusals.set("applicant.save", { code, detail: "no" });
  await user.type(await details.findByRole("textbox", { name }), `${typed}{Enter}`);
  await waitFor(() => expect(details.getByRole("alert").textContent).toBe(reason));
  const field = details.getByRole<HTMLInputElement>("textbox", { name });
  expect([field.value, field.getAttribute("aria-describedby")]).toEqual([typed, details.getByRole("alert").id]);
});

test("2 refused fields each keep their own reason", async () => {
  const { core, user, details } = await launch();
  core.refusals.set("applicant.save", { code: "email_invalid", detail: "no" });
  await user.type(await details.findByRole("textbox", { name: "Email" }), "asha@{Enter}");
  await details.findByRole("alert");
  core.refusals.set("applicant.save", { code: "not_a_web_link", detail: "no" });
  await user.type(details.getByRole("textbox", { name: "Website" }), "my site{Enter}");
  await waitFor(() => expect(details.getAllByRole("alert").map(({ textContent }) => textContent)).toEqual([
    "Not saved. This is not a full email address. Type one such as asha@example.com.",
    "Not saved. This is not a link to a web page. Copy it from your browser's address bar.",
  ]));
});

test("the kept answer typed again takes the place of a refused one", async () => {
  const { core, user, details } = await launch();
  const email = () => details.getByRole<HTMLInputElement>("textbox", { name: "Email" });
  await user.type(await details.findByRole("textbox", { name: "Email" }), "asha@example.com{Enter}");
  await waitFor(() => expect(core.applying.facts().email).toBe("asha@example.com"));
  core.refusals.set("applicant.save", { code: "email_invalid", detail: "the email is not 1 address" });
  await user.clear(email());
  await user.type(email(), "asha@{Enter}");
  await details.findByRole("alert");
  core.refusals.clear();
  await user.clear(email());
  await user.type(email(), "asha@example.com{Enter}");
  await waitFor(() => expect(details.queryByRole("alert")).toBeNull());
  expect(email().value).toBe("asha@example.com");
});

test("the questions of every form stand first, and an answer can change", async () => {
  const core = fakeCore();
  core.applying.ask({ key: "relative", label: "Do you have a relative here?", kind: "choice", options: ["Yes", "No"], answer: "No", sends: [], ready: [] });
  const { user, details } = await launch(core);
  const pick = await details.findByRole<HTMLSelectElement>("combobox", { name: "Do you have a relative here?" });
  expect(pick.value).toBe("No");
  await user.selectOptions(pick, "Yes");
  await waitFor(() => expect(core.sent.at(-1)).toEqual({ name: "applicant.answer", input: { key: "relative", answer: "Yes", sends: false } }));
});

test("a pick sends no form, and 1 press of a button sends each form that waited for it", async () => {
  const core = fakeCore();
  const shift = { key: "shift", label: "Which shift?", kind: "choice" as const, options: ["Day", "Night"], answer: null, sends: ["Fake Beta", "Fake Gamma"], ready: [] };
  core.applying.ask(shift);
  const { user, details } = await launch(core);
  await user.selectOptions(await details.findByRole("combobox", { name: "Which shift?" }), "Night");
  const button = await details.findByRole("button", { name: "Send to Fake Beta and Fake Gamma, Which shift?" });
  expect(details.queryByText(/^Saving an answer/)).toBeNull();
  expect(details.queryByRole("status")).toBeNull();
  expect(await violations()).toEqual([]);
  await user.click(button);
  expect((await details.findByRole("status")).textContent).toBe("Saving an answer also sends your application to Fake Beta and Fake Gamma. It starts soon.");
  expect(details.queryByRole("button", { name: /^Send to/ })).toBeNull();
  expect(core.sent.filter(({ name }) => name === "applicant.answer").map(({ input }) => input)).toEqual([
    { key: "shift", answer: "Night", sends: false },
    { key: "shift", answer: "Night", sends: true },
  ]);
});

test("an answer of several options shows each one ticked", async () => {
  const core = fakeCore();
  core.applying.ask({ key: "shifts", label: "What shifts are you applying for?", kind: "choices", options: ["Evenings", "Nights", "Days"], answer: "Evenings\nDays", sends: [], ready: [] });
  const { details } = await launch(core);
  const shifts = within(await details.findByRole("group", { name: "What shifts are you applying for?" }));
  const ticked = shifts.getAllByRole<HTMLInputElement>("checkbox").map(({ checked }) => checked);
  expect(ticked).toEqual([true, false, true]);
});

test("a question says which waiting form its answer sends, before the user saves it", async () => {
  const core = fakeCore();
  const licence = { key: "licence", label: "Your licence?", kind: "text" as const, options: [], answer: null };
  core.applying.ask({ ...licence, sends: ["Kelpie Pay"], ready: [] }, { ...licence, key: "team", label: "Which team?", sends: [], ready: [] });
  const { details } = await launch(core);
  const field = await details.findByRole("textbox", { name: "Your licence?", description: "Saving an answer also sends your application to Kelpie Pay." });
  expect(field).toBeTruthy();
  expect(details.getAllByText(/^Saving an answer/)).toHaveLength(1);
});

test("SRI-82: a save names exactly the forms that the core says it sends, 1 that joined since too", async () => {
  const core = fakeCore();
  const badge = { key: "badge", label: "What colour is your badge?", kind: "text" as const, options: [], answer: null };
  core.applying.ask({ ...badge, sends: ["Fake Beta"], ready: [] });
  const { user, details } = await launch(core);
  await user.type(await details.findByRole("textbox", { name: badge.label }), "Blue");
  core.applying.ask({ ...badge, sends: ["Fake Beta", "Fake Gamma"], ready: [] });
  await user.click(details.getByRole("button", { name: `Save, ${badge.label}` }));
  const said = await details.findByRole("status");
  expect(said.textContent).toBe("Saving an answer also sends your application to Fake Beta and Fake Gamma. It starts soon.");
  expect(details.getAllByText(/^Saving an answer/)).toHaveLength(1);
  core.applying.ask({ ...badge, answer: "Blue", sends: [], ready: [] });
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "succeeded", progress: null, progress_note: null, error_code: null });
  expect(details.getByRole("status")).toBe(said);
  await user.click(screen.getByRole("button", { name: "Applicant details" }));
  await waitFor(() => expect(details.queryByRole("status")).toBeNull());
});

test("SRI-82: an open screen names a form that starts to wait, and keeps what the user types", async () => {
  const core = fakeCore();
  const badge = { key: "badge", label: "What colour is your badge?", kind: "text" as const, options: [], answer: null };
  core.applying.ask({ ...badge, sends: ["Fake Beta"], ready: [] });
  const { user, details } = await launch(core);
  const field = await details.findByRole<HTMLTextAreaElement>("textbox", { name: badge.label });
  await user.type(field, "Bl");
  core.applying.ask({ ...badge, sends: ["Fake Beta", "Fake Gamma"], ready: [] });
  await emit(eventChannel, { type: "operation.changed", id: "op-1", kind: "apply", state: "failed", progress: null, progress_note: null, error_code: "needs_answer" });
  await waitFor(() => expect(field.getAttribute("aria-describedby")).not.toBeNull());
  expect(await details.findByText("Saving an answer also sends your application to Fake Beta and Fake Gamma.")).toBeTruthy();
  expect(field.value).toBe("Bl");
});

test("SRI-82: a text, a number and a date with the same words each take their own kind of answer", async () => {
  const core = fakeCore();
  const label = "Badge for the first morning";
  const asked = (["text", "number", "date"] as const).map((kind) => ({ key: kind, label, kind, options: [], answer: null, sends: [], ready: [] }));
  core.applying.ask(...asked);
  const { user, details } = await launch(core);
  await details.findAllByLabelText(label);
  const fields = details.getAllByLabelText<HTMLInputElement>(label);
  expect(fields.map(({ type }) => type)).toEqual(["textarea", "number", "date"]);
  for (const [at, says] of ["In 3 weeks", "21", "2027-02-01"].entries()) {
    const field = details.getAllByLabelText(label)[at];
    if (field === undefined) throw new Error(`no field ${at}`);
    await user.type(field, says);
    await user.click(details.getAllByRole("button", { name: `Save, ${label}` })[at] as HTMLElement);
  }
  const saved = core.sent.filter(({ name }) => name === "applicant.answer").map(({ input }) => input);
  await waitFor(() => expect(core.sent.filter(({ name }) => name === "applicant.answer")).toHaveLength(3));
  expect(saved).toEqual([
    { key: "text", answer: "In 3 weeks", sends: true },
    { key: "number", answer: "21", sends: true },
    { key: "date", answer: "2027-02-01", sends: true },
  ]);
});

test("the details break no rule of accessibility", async () => {
  const { user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "Add a country" }), "Germany");
  await details.findByRole("combobox", { name: "Germany" });
  expect(await violations()).toEqual([]);
});
