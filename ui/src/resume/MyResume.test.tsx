/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { screen, within } from "@testing-library/dom";
import { userEvent } from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, expect, test, vi } from "vitest";
import type { ErrorCode, ImportedResume, Resume, ResumeWarningCode } from "../api/types";
import { type FakeCore, fakeCore, fakeDisplay, openPage, openResume, openSettings } from "../tests/fakes";

const markdown = `# Asha Raman

asha@example.com

## Experience

### Backend Engineer, Corvid Labs

- Cut the p99 from **900 ms** to 120 ms.
`;
const kept: Resume = {
  markdown,
  version: 7,
  source_format: "docx",
  source_filename: "asha.docx",
  updated_at: Date.UTC(2026, 11, 24, 12),
  warnings: [
    { code: "no_phone", line: null },
    { code: "job_no_dates", line: 7 },
  ],
};
const broke = { code: "store_failed", detail: "the disk is full" };

async function launch(core: FakeCore = fakeCore()) {
  mockIPC(core.answer);
  fakeDisplay();
  await openPage();
  const user = userEvent.setup();
  await openResume(user);
  await screen.findByRole("heading", { name: /My resume|سيرتي الذاتية/, level: 1 });
  return { core, user };
}

function picker(): HTMLInputElement {
  const input = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (input === null) throw new Error("the screen has no file picker");
  return input;
}

function file(text = "# Zoë Lindqvist\n", name = "zoë.md"): File {
  return new File([text], name);
}

function hold(core: FakeCore, action: string): () => void {
  let release = (): void => undefined;
  core.holds.set(
    action,
    new Promise((resolve) => {
      release = resolve;
    }),
  );
  return () => release();
}

function sent(core: FakeCore, action: string): unknown[] {
  return core.sent.filter(({ name }) => name === action).map(({ input }) => input);
}

function editor(): Promise<HTMLTextAreaElement> {
  return screen.findByRole<HTMLTextAreaElement>("textbox", { name: "The text of your resume, in markdown" });
}

function press(name: string): HTMLButtonElement {
  return screen.getByRole<HTMLButtonElement>("button", { name });
}

async function violations(): Promise<string[]> {
  const { violations: found } = await axe.run(document, {
    runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"] },
    rules: { "color-contrast": { enabled: false } },
  });
  return found.map(({ id, nodes }) => `${id}: ${nodes.map(({ html }) => html).join(" ")}`);
}

afterEach(() => {
  clearMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

test("with no resume kept, the screen asks for a file and names the kinds the app reads", async () => {
  await launch();
  expect(await screen.findByRole("heading", { name: "Upload your latest resume" })).toBeTruthy();
  expect(screen.getByText("PDF, DOCX, ODT, Markdown, or TXT, up to 20 MB.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
});

test("a picked file shows as a page, is saved only on Use this resume, and then is the kept resume", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file());
  const page = await screen.findByRole("article", { name: "zoë.md" });
  expect(within(page).getByRole("heading", { name: "Zoë Lindqvist" })).toBeTruthy();
  expect(screen.getByText("The resume check found nothing to fix.")).toBeTruthy();
  expect(screen.getByRole("status").textContent).toBe("The app read zoë.mdIt is not saved yet.If an AI model is connected, it reads a new resume 1 time to suggest job titles. On a plan, this call costs extra only if the plan is used up. If you pay for each call, it likely costs less than 2 cents.");
  expect(sent(core, "resume.import")).toEqual([{ filename: "zoë.md", bytes: Buffer.from("# Zoë Lindqvist\n").toString("base64") }]);
  expect(sent(core, "resume.save")).toEqual([]);

  await user.click(press("Use this resume"));
  expect(await screen.findByRole("article", { name: "My resume" })).toBeTruthy();
  expect(sent(core, "resume.save")).toEqual([{ markdown: "# Zoë Lindqvist\n", source_format: "md", source_filename: "zoë.md" }]);
  expect(screen.getByText(/^Version 1 · .* · zoë\.md$/)).toBeTruthy();
});

test("R4.5: each finding of the resume check shows with the words of its line", async () => {
  await launch(fakeCore({ resume: kept }));
  const check = await screen.findByRole("region", { name: "Check these in your resume" });
  expect(within(check).getAllByRole("listitem").map((row) => [...row.children].map((line) => line.textContent))).toEqual([
    ["It has no phone number."],
    ["This job has no dates.", "Backend Engineer, Corvid Labs"],
  ]);
});

test("R4.5: an import names a PDF page that is a picture apart from a line it could not read", async () => {
  const core = fakeCore();
  const warnings = [
    { code: "unreadable", line: 1 },
    { code: "unreadable", line: null },
  ];
  core.answers.set("resume.import", { markdown: "Asha R�man", format: "pdf", warnings });
  const { user } = await launch(core);
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file("%PDF", "asha.pdf"));
  const rows = within(await screen.findByRole("region", { name: "Check these in your resume" })).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual([
    "The app could not read every letter of this line.Asha R�man",
    "A page of the PDF is a picture, so its text is missing.",
  ]);
});

const findings: Readonly<Record<ResumeWarningCode, string>> = {
  not_a_resume: "This does not read like a resume.",
  flat: "It has no headings and no bullet points.",
  instructions: "This line gives orders to an AI.",
  no_email: "It has no email address.",
  no_phone: "It has no phone number.",
  job_no_dates: "This job has no dates.",
  dates_backwards: "These dates end before they start.",
  job_no_bullets: "This job says nothing about the work.",
  unreadable: "The app could not read every letter of this line.",
};

test("R4.5: every finding the importer can return shows in its own words before the resume is saved", async () => {
  const core = fakeCore();
  const codes = Object.keys(findings) as ResumeWarningCode[];
  const imported: ImportedResume = { markdown, format: "docx", warnings: codes.map((code) => ({ code, line: 7 })) };
  core.answers.set("resume.import", imported);
  const { user } = await launch(core);
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file("PK", "asha.docx"));
  const rows = within(await screen.findByRole("region", { name: "Check these in your resume" })).getAllByRole("listitem");
  expect(rows.map((row) => row.textContent)).toEqual(Object.values(findings).map((words) => `${words}Backend Engineer, Corvid Labs`));
  expect(screen.queryByText("The resume check found nothing to fix.")).toBeNull();
  expect(sent(core, "resume.save")).toEqual([]);
});

test.each([
  ["a clean resume", [], "The resume check found nothing to fix."],
  ["a resume with a finding", [{ code: "no_phone", line: null }], "It has no phone number."],
] satisfies [string, Resume["warnings"], string][])("the editor shows no verdict on text the check has not read, for %s", async (_what, warnings, verdict) => {
  const core = fakeCore({ resume: { ...kept, warnings } });
  const { user } = await launch(core);
  expect(await screen.findByText(verdict)).toBeTruthy();
  await user.click(press("Edit"));
  await user.type(await editor(), "x");
  expect(screen.queryByText(verdict)).toBeNull();

  core.answers.set("resume.save", { ...kept, version: 8, warnings: [{ code: "no_email", line: null }] });
  await user.click(press("Save"));
  expect(await screen.findByText("It has no email address.")).toBeTruthy();
  expect(screen.queryByText(verdict)).toBeNull();
});

test("Edit opens the markdown, and Save keeps the change as the next version of the same file", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  const text = await editor();
  expect(text.value).toBe(markdown);
  expect(document.activeElement).toBe(text);
  expect(press("Save").disabled).toBe(true);
  await user.type(text, "- Led 5 engineers.");
  await user.click(press("Save"));
  const page = await screen.findByRole("article", { name: "My resume" });
  expect(within(page).getByText("Led 5 engineers.")).toBeTruthy();
  expect(screen.getByText(/^Version 8 · .* · asha\.docx$/)).toBeTruthy();
  expect(sent(core, "resume.save")).toEqual([
    { markdown: `${markdown}- Led 5 engineers.`, source_format: "docx", source_filename: "asha.docx", is_edit: true },
  ]);
});

test("Cancel drops the change, and a resume with no text can't be saved", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  const text = await editor();
  await user.clear(text);
  await user.type(text, " ");
  expect(press("Save").disabled).toBe(true);
  await user.click(press("Cancel"));
  expect(await screen.findByRole("heading", { name: "Asha Raman" })).toBeTruthy();
  expect(sent(core, "resume.save")).toEqual([]);
});

test("a change that is not saved yet is still there after a visit to Settings", async () => {
  const { user } = await launch(fakeCore({ resume: kept }));
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  await user.type(await editor(), "- Led 5 engineers.");
  await openSettings(user);
  await user.click(press("My resume"));
  expect((await editor()).value).toBe(`${markdown}- Led 5 engineers.`);
});

test("when a change does not save, the text stays, the screen names the cause, and Save saves it", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  await user.type(await editor(), "- Led 5 engineers.");
  core.refusals.set("resume.save", broke);
  await user.click(press("Save"));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "My resume did not save" })).toBeTruthy();
  expect(alert.textContent).toContain("store_failed");
  expect(alert.textContent).not.toContain("the disk is full");
  expect((await editor()).value).toBe(`${markdown}- Led 5 engineers.`);
  expect(core.reported).toEqual([expect.objectContaining({ action: "resume.save", code: "store_failed" })]);

  core.refusals.clear();
  await user.click(press("Save"));
  expect(await screen.findByText(/^Version 8/)).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("while a change saves, nothing on the screen can alter or drop it", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await user.click(await screen.findByRole("button", { name: "Edit" }));
  const text = await editor();
  expect(document.querySelector('input[type="file"]')).toBeNull();
  await user.type(text, "x");
  const release = hold(core, "resume.save");
  await user.dblClick(press("Save"));
  await user.type(text, "y");
  expect([text.value, press("Save").disabled, press("Cancel").disabled]).toEqual([`${markdown}x`, true, true]);
  release();
  expect(await screen.findByText(/^Version 8/)).toBeTruthy();
  expect(sent(core, "resume.save")).toHaveLength(1);
});

test("a second file names the version it replaces, and Keep the old one leaves that version", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await screen.findByRole("article", { name: "My resume" });
  await user.upload(picker(), file());
  await screen.findByRole("article", { name: "zoë.md" });
  expect(screen.getByRole("status").textContent).toBe("The app read zoë.mdIt replaces version 7 when you use it.If an AI model is connected, it reads a new resume 1 time to suggest job titles. On a plan, this call costs extra only if the plan is used up. If you pay for each call, it likely costs less than 2 cents.");
  await user.click(press("Keep the old one"));
  expect(await screen.findByRole("heading", { name: "Asha Raman" })).toBeTruthy();
  expect(core.resume()).toEqual(kept);
});

test("while a picked file saves, no other file can be picked and it can't be dropped", async () => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  await screen.findByRole("article", { name: "My resume" });
  await user.upload(picker(), file());
  await screen.findByRole("article", { name: "zoë.md" });
  const release = hold(core, "resume.save");
  await user.click(press("Use this resume"));
  expect(document.querySelector('input[type="file"]')).toBeNull();
  expect([press("Keep the old one").disabled, press("Use this resume").disabled]).toEqual([true, true]);
  release();
  expect(await screen.findByText(/^Version 8/)).toBeTruthy();
});

test("when a picked file does not save, Save again saves it", async () => {
  const { core, user } = await launch();
  core.refusals.set("resume.save", broke);
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file());
  await user.click(await screen.findByRole("button", { name: "Use this resume" }));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "zoë.md did not save" })).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Zoë Lindqvist" })).toBeTruthy();
  core.refusals.clear();
  await user.click(press("Save again"));
  expect(await screen.findByText(/^Version 1/)).toBeTruthy();
});

const refusals: Readonly<Record<Extract<ErrorCode, `doc_${string}` | "text_not_utf8" | "pages_no_preview" | "pdf_no_text">, string>> = {
  doc_format_unsupported: "The app does not read this kind of file. Save it as .docx or PDF.",
  doc_too_large: "The file is too big, or it holds more text than a resume.",
  doc_empty: "The file is empty.",
  doc_no_text: "The file holds no text.",
  doc_unreadable: "The file is damaged. Save it again and retry.",
  doc_unsafe: "The app does not open this file, because a part of it is not safe. Save it as PDF.",
  doc_password_protected: "The file has a password. Save a copy without it.",
  doc_timed_out: "The app could not finish reading this file.",
  text_not_utf8: "The app could not read the letters of this text file. Save it as UTF-8.",
  pages_no_preview: "This Pages file holds no preview. Export it from Pages as PDF.",
  pdf_no_text: "This PDF holds pictures of text, not text. Export it again from the program that made it.",
};

test.each(Object.entries(refusals))("a file refused with %s says why, the kept resume stays, and the next file works", async (code, words) => {
  const { core, user } = await launch(fakeCore({ resume: kept }));
  core.refusals.set("resume.import", { code, detail: "from the importer" });
  await screen.findByRole("article", { name: "My resume" });
  await user.upload(picker(), file("junk", "asha.pdf"));
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not read asha.pdf" })).toBeTruthy();
  expect(alert.textContent).toContain(words);
  expect(screen.getByRole("heading", { name: "Asha Raman" })).toBeTruthy();
  core.refusals.clear();
  await user.upload(picker(), file());
  expect(await screen.findByRole("article", { name: "zoë.md" })).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("an unreadable file leaves the read one that is not saved yet, and a save clears the reason", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file());
  await screen.findByRole("article", { name: "zoë.md" });
  core.refusals.set("resume.import", { code: "doc_empty", detail: "from the importer" });
  await user.upload(picker(), file("", "empty.md"));
  expect(within(await screen.findByRole("alert")).getByRole("heading").textContent).toBe("The app could not read empty.md");
  expect(screen.getByRole("article", { name: "zoë.md" })).toBeTruthy();
  await user.click(press("Use this resume"));
  await screen.findByText(/^Version 1/);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(core.resume()?.source_filename).toBe("zoë.md");
});

test("a file over 20 MB is refused before its bytes go to the core", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  const big = file();
  Object.defineProperty(big, "size", { value: 20 * 2 ** 20 + 1 });
  await user.upload(picker(), big);
  expect((await screen.findByRole("alert")).textContent).toContain("doc_too_large");
  expect(sent(core, "resume.import")).toEqual([]);
});

test("an empty file goes to the core, which refuses it", async () => {
  const { core, user } = await launch();
  core.refusals.set("resume.import", { code: "doc_empty", detail: "the file has 0 bytes" });
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file(""));
  expect((await screen.findByRole("alert")).textContent).toContain("doc_empty");
  expect(sent(core, "resume.import")).toEqual([{ filename: "zoë.md", bytes: "" }]);
});

test("a file the browser gives no base64 for fails with NoBase64, and nothing goes to the core", async () => {
  const { core, user } = await launch();
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  vi.spyOn(FileReader.prototype, "result", "get").mockReturnValue("data:");
  await user.upload(picker(), file());
  const alert = await screen.findByRole("alert");
  expect(within(alert).getByRole("heading", { name: "The app could not read zoë.md" })).toBeTruthy();
  expect(alert.textContent).toContain("The app got an answer it did not expect.");
  expect(core.reported).toEqual([expect.objectContaining({ name: "NoBase64" })]);
  expect(sent(core, "resume.import")).toEqual([]);
});

test("Cancel while the app reads a file brings the upload back, and the late answer changes nothing", async () => {
  const { core, user } = await launch();
  const release = hold(core, "resume.import");
  await screen.findByRole("heading", { name: "Upload your latest resume" });
  await user.upload(picker(), file());
  expect((await screen.findByRole("status")).textContent).toContain("Reading");
  await user.click(press("Cancel"));
  core.holds.clear();
  await user.upload(picker(), file("# Second\n", "second.md"));
  await screen.findByRole("article", { name: "second.md" });
  release();
  await user.tab();
  await user.click(press("Use this resume"));
  await screen.findByText(/^Version 1/);
  expect(sent(core, "resume.save")).toEqual([{ markdown: "# Second\n", source_format: "md", source_filename: "second.md" }]);
});

test("when the kept resume does not open, the screen offers no upload over it, and Try again opens it", async () => {
  const core = fakeCore({ resume: kept });
  core.refusals.set("resume.get", broke);
  const { user } = await launch(core);
  expect(within(await screen.findByRole("alert")).getByRole("heading", { name: "Your resume did not open" })).toBeTruthy();
  expect(document.querySelector('input[type="file"]')).toBeNull();
  core.refusals.clear();
  await user.click(press("Try again"));
  expect(await screen.findByRole("heading", { name: "Asha Raman" })).toBeTruthy();
});

test("a resume's text stays text: no HTML runs, and a link opens only for http, https and mailto", async () => {
  const hostile = [
    "<img src=x onerror=alert(1)>",
    "[run](javascript:alert(1)) [data](data:text/html,x)",
    "[site](https://asha.example) [mail](mailto:asha@example.com)",
  ].join("\n\n");
  await launch(fakeCore({ resume: { ...kept, markdown: hostile, warnings: [] } }));
  const page = await screen.findByRole("article", { name: "My resume" });
  expect(page.querySelector("img")).toBeNull();
  expect(page.textContent).toContain("<img src=x onerror=alert(1)>");
  expect(within(page).getAllByRole("link").map((link) => link.getAttribute("href"))).toEqual(["https://asha.example", "mailto:asha@example.com"]);
});

test("ui.md section 3.2: the page draws the name in capitals, a job in bold like a job in a heading, and each at the font's own line height", async () => {
  const both = "# Asha Raman\n\n**Languages:** Hindi\n\n## Experience\n\n### Backend Engineer, Corvid Labs\n\n**Data Engineer, Lumen Health**\nBerlin";
  await launch(fakeCore({ resume: { ...kept, markdown: both, warnings: [] } }));
  const article = await screen.findByRole("article", { name: "My resume" });
  expect(article.classList).toContain("[&_h2]:uppercase");
  const page = within(article);
  const type = (level: number): string[][] => page.getAllByRole("heading", { level }).map(({ textContent, className }) => [textContent, className]);
  const job = "mt-1.5 text-14.5 leading-normal font-bold";
  expect(type(2)).toEqual([["Asha Raman", "text-23 leading-normal font-extrabold tracking-name"]]);
  expect(type(3)).toEqual([["Experience", expect.stringMatching(/ text-12 leading-normal font-extrabold tracking-paper .*uppercase$/)]]);
  expect(type(4)).toEqual([["Backend Engineer, Corvid Labs", job], ["Data Engineer, Lumen Health", job]]);
  expect(page.getByText("Languages:").tagName).toBe("STRONG");
});

test("the page draws lists, a table, a quote and bold words from the markdown", async () => {
  const rich = "1. First\n2. Second\n\n- **Go**\n  and Rust\n\n> Quoted\n\n| Year | Degree |\n|---|---|\n| 2019 | B.E. |\n\n---\n\nC\\# and `sql`";
  await launch(fakeCore({ resume: { ...kept, markdown: rich, warnings: [] } }));
  const page = await screen.findByRole("article", { name: "My resume" });
  expect([...page.querySelectorAll("ol > li, ul > li")].map((item) => item.textContent)).toEqual(["First", "Second", "Go and Rust"]);
  expect([...page.querySelectorAll("tr")].map((row) => [...row.children].map((cell) => cell.textContent))).toEqual([["Year", "Degree"], ["2019", "B.E."]]);
  expect(page.querySelector("blockquote")?.textContent).toBe("Quoted");
  expect(page.querySelector("strong")?.textContent).toBe("Go");
  expect(page.querySelectorAll("hr")).toHaveLength(1);
  expect(page.lastElementChild?.textContent).toBe("C# and sql");
});

test.each(["en", "ar"] as const)("R1.18: axe finds no WCAG 2.2 AA violation on any state of My resume in %s", async (language) => {
  const core = fakeCore({ settings: { language } });
  const { user } = await launch(core);
  await vi.waitFor(() => picker());
  expect(await violations()).toEqual([]);

  core.answers.set("resume.import", { markdown, format: "docx", warnings: kept.warnings });
  await user.upload(picker(), file());
  await screen.findByRole("article");
  expect(await violations()).toEqual([]);

  await user.click(within(screen.getByRole("main")).getAllByRole("button").at(-1) as HTMLElement);
  await vi.waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  expect(await violations()).toEqual([]);

  await user.click(within(screen.getByRole("main")).getAllByRole("button").at(-1) as HTMLElement);
  await screen.findByRole("textbox");
  expect(await violations()).toEqual([]);
});
