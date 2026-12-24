import { expect, test } from "vitest";
import { errorCodes, eventChannel, readErrorCode, readFields, readNoInput, readNoOutput, readOpenedLink, readOpenExternal, readOutput, readSettingsPatch } from "./types";

function fail(field: string, expected: string): never {
  throw new Error(`${field}: ${expected}`);
}

test("R1.5: the UI holds each of the core's error codes, and reads each", () => {
  expect(errorCodes).toEqual([
    "unknown_action",
    "invalid_input",
    "invalid_output",
    "action_panicked",
    "link_refused",
    "link_not_opened",
    "database_too_new",
    "database_unreadable",
    "data_folder_unwritable",
    "backup_failed",
    "migration_failed",
    "store_panicked",
    "store_failed",
    "auth_failed",
    "key_limit",
    "credits_out",
    "refused_content",
    "quota_exceeded",
    "rate_limited",
    "provider_error",
    "timeout",
    "empty_reply",
    "network",
    "reply_cut",
    "reply_too_large",
    "model_unavailable",
    "bad_request",
    "unknown_reply",
    "cancelled",
    "doc_format_unsupported",
    "doc_too_large",
    "doc_empty",
    "doc_no_text",
    "doc_unreadable",
    "doc_unsafe",
    "doc_password_protected",
    "doc_timed_out",
    "text_not_utf8",
    "pages_no_preview",
    "pdf_no_text",
  ]);
  expect(errorCodes.map((code) => readErrorCode(code, "code", fail))).toEqual(errorCodes);
});

test("R1.6: the core's events arrive on the channel core-event", () => {
  expect(eventChannel).toBe("core-event");
});

test.each([
  ["at the top of the answer", "", "hint"],
  ["inside a field", "data", "data.hint"],
])("R1.6: a field the contract lacks %s is named by its path", (_where, at, path) => {
  expect(() => readFields({ hint: 1 }, at, fail, [])).toThrow(`${path}: no such field`);
});

test.each([
  ["readNoInput", readNoInput],
  ["readNoOutput", readNoOutput],
])("R1.6: %s reads an empty object, and refuses any field and any non-object by name", (_name, read) => {
  expect(read({}, "", fail)).toEqual({});
  expect(() => read({ "Stryker was here": 1 }, "", fail)).toThrow("Stryker was here: no such field");
  expect(() => read(null, "input", fail)).toThrow("input: an object");
});

test.each([
  ["no field", {}],
  ["only the language", { language: "ar" }],
  ["only the theme", { theme: "dark" }],
  ["only the log window", { log_retention_days: 7 }],
  ["only the operations window", { operations_retention_days: 365 }],
  ["both windows kept for good", { log_retention_days: null, operations_retention_days: null }],
])("R2.12: a settings patch with %s reads as written, and a field it leaves out stays absent", (_kind, patch) => {
  expect(readSettingsPatch(patch, "input", fail)).toStrictEqual(patch);
});

test.each([
  ["a log window nobody offers", { log_retention_days: 365 }, "input.log_retention_days: one of 7, 30, 90, null"],
  ["an operations window nobody offers", { operations_retention_days: 7 }, "input.operations_retention_days: one of 30, 90, 365, null"],
  ["a field the contract lacks", { country: "IN" }, "input.country: no such field"],
  ["no object", null, "input: an object"],
  ["a language nobody offers", { language: "ko" }, 'input.language: one of "en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"'],
  ["a theme nobody offers", { theme: "sepia" }, 'input.theme: one of "light", "system", "dark"'],
])("R2.12: a settings patch with %s is refused by the field's name", (_kind, patch, refused) => {
  expect(() => readSettingsPatch(patch, "input", fail)).toThrow(refused);
});

test.each([
  ["the input of app.open_external", readOpenExternal],
  ["the output of app.open_external", readOpenedLink],
])("R1.9: %s holds a link, and is refused by the field's name when it holds no text", (_kind, read) => {
  expect(read({ url: "https://a.b/c" }, "link", fail)).toStrictEqual({ url: "https://a.b/c" });
  expect(() => read({ url: 1 }, "link", fail)).toThrow("link.url: a string");
});

test("R1.9: an answer of app.open_external is read as the opened link, with its fields named from the top", () => {
  const read = readOutput["app.open_external"];
  expect(read({ url: "https://a.b/c" }, fail)).toStrictEqual({ url: "https://a.b/c" });
  expect(() => read({}, fail)).toThrow(/^url: a string$/);
});

test("R4.1: an imported resume is read with its warnings, and a bad warning is named by its place", () => {
  const read = readOutput["resume.import"];
  const warnings = [{ code: "no_phone", line: null }, { code: "job_no_dates", line: 11 }];
  const resume = { markdown: "# Ada Example\n", format: "txt", warnings };
  expect(read(resume, fail)).toStrictEqual(resume);
  expect(() => read({ ...resume, warnings: [...warnings, { code: "no_phone" }] }, fail)).toThrow("warnings[2].line: an integer");
  expect(() => read({ ...resume, warnings: null }, fail)).toThrow("warnings: a list");
});
