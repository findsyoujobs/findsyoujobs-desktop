/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, waitFor, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";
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

test("a notice period is saved only once the user typed its days", async () => {
  const { core, user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "When you can start" }), "After a notice period");
  const days = await details.findByRole("spinbutton", { name: "days of notice" });
  await user.click(days);
  await user.tab();
  expect(saves(core)).toEqual([]);
  await user.type(days, "60");
  await user.tab();
  await waitFor(() => expect(core.applying.facts().notice).toEqual({ type: "working", days: 60 }));
  await user.selectOptions(details.getByRole("combobox", { name: "When you can start" }), "At once");
  await waitFor(() => expect(core.applying.facts().notice).toEqual({ type: "available" }));
});

test("the pay now is in the currency of the country the user lives in", async () => {
  const { core, user, details } = await launch(fakeCore({ settings: { country: "IN" } }));
  await user.type(await details.findByRole("textbox", { name: "Your pay now, a year" }), "18,00,000{Enter}");
  await waitFor(() => expect(core.applying.facts().current_pay).toEqual({ amount: 1_800_000, currency: "INR" }));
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
  core.applying.ask({ key: "relative", label: "Do you have a relative here?", options: ["Yes", "No"], answer: "No", application_id: null });
  const { user, details } = await launch(core);
  const pick = await details.findByRole<HTMLSelectElement>("combobox", { name: "Do you have a relative here?" });
  expect(pick.value).toBe("No");
  await user.selectOptions(pick, "Yes");
  await waitFor(() => expect(core.sent.at(-1)).toEqual({ name: "applicant.answer", input: { key: "relative", answer: "Yes" } }));
});

test("the details break no rule of accessibility", async () => {
  const { user, details } = await launch();
  await user.selectOptions(await details.findByRole("combobox", { name: "Add a country" }), "Germany");
  await details.findByRole("combobox", { name: "Germany" });
  expect(await violations()).toEqual([]);
});
