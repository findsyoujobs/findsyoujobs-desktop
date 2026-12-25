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

test("a change the core refuses says so, and saves again on request", async () => {
  const { core, user, details } = await launch();
  core.refusals.set("applicant.save", { code: "invalid_input", detail: "the email has no @" });
  await user.type(await details.findByRole("textbox", { name: "Email" }), "asha{Enter}");
  const alert = within(await details.findByRole("alert"));
  expect(alert.getByText("Your applicant details did not save")).toBeTruthy();
  core.refusals.clear();
  await user.click(alert.getByRole("button", { name: "Save again" }));
  await waitFor(() => expect(core.applying.facts().email).toBe("asha"));
  await waitFor(() => expect(details.queryByRole("alert")).toBeNull());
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
