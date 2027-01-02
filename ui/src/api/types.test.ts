import { expect, test } from "vitest";
import {
  errorCodes,
  eventChannel,
  readErrorCode,
  readEvent,
  readFields,
  readOperationInput,
  readListInput,
  readNoInput,
  readNoOutput,
  readOpenedLink,
  readOpenExternal,
  readOperation,
  readOperations,
  readOperationState,
  readOutput,
  readRequestedBy,
  readSettingsPatch,
} from "./types";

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
    "folder_not_opened",
    "unknown_kind",
    "no_lane",
    "unknown_operation",
    "not_retryable",
    "retry_from_surface",
    "run_panicked",
    "cancel_forced",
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
    "extra_usage_off",
    "paused",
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
    "no_model",
    "provider_changed",
    "price_reached",
    "no_resume",
    "address_invalid",
    "key_invalid",
    "key_missing",
    "cli_missing",
    "cli_signed_out",
    "cli_pays_per_call",
    "cli_overridden",
    "cli_started_on_key",
    "cli_unsupported",
    "keychain_unavailable",
    "score_unparseable",
    "posting_closed",
    "posting_empty",
    "resume_flat",
    "document_unparseable",
    "gate_failed",
    "unknown_document",
    "document_superseded",
    "browser_missing",
    "browser_too_old",
    "browser_failed",
    "browser_timed_out",
    "page_closed",
    "file_not_written",
    "titles_unparseable",
    "no_title",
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
    "unknown_job",
    "board_unknown",
    "board_closed",
    "board_unreachable",
    "board_busy",
    "board_unreadable",
    "board_timed_out",
    "board_refused",
    "board_incomplete",
    "no_identity",
    "not_a_web_link",
    "already_tracked",
    "unknown_application",
    "unknown_question",
    "needs_answer",
    "answer_not_offered",
    "file_needed",
    "name_needed",
    "account_needed",
    "captcha_shown",
    "email_code_needed",
    "form_not_found",
    "form_stuck",
    "banner_stays",
    "field_not_filled",
    "upload_unfinished",
    "submit_refused",
    "submit_unconfirmed",
    "stopped_before_submit",
    "request_held_back",
    "already_sent",
    "form_on_its_way",
    "application_rejected",
    "no_link",
    "resume_not_written",
    "answers_unparseable",
    "mail_off",
    "no_mailbox",
    "mail_refused",
    "mail_denied",
    "mail_app_refused",
    "mail_needs_approval",
    "mail_no_inbox",
    "mail_unregistered",
    "mail_unreachable",
    "mail_unreadable",
    "mail_timeout",
    "mail_unparseable",
    "mail_gone",
    "mail_moved",
    "unknown_mail",
    "email_invalid",
    "phone_invalid",
    "unknown_chat",
    "agent_unparseable",
    "too_many_calls",
    "turn_stopped",
    "only_the_user",
    "autopilot_off",
    "no_sending",
    "read_only",
    "no_page",
    "no_click",
    "no_choose",
    "no_type",
    "no_upload",
    "element_expired",
    "people_off",
    "people_signed_out",
    "people_checkpoint",
    "people_paused",
    "person_gone",
    "site_changed",
    "ask_is_out",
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
  ["a field the contract lacks", { mood: "calm" }, "input.mood: no such field"],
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

const operation = {
  id: "op-1",
  kind: "data_export",
  state: "failed",
  requested_by: "user",
  job_id: "job-1",
  application_id: "application-1",
  contact_id: "contact-1",
  progress: 0.5,
  progress_note: "2 of 4 tables",
  error_code: "no_lane",
  created_at: 1,
  started_at: 2,
  finished_at: 3,
  retried_as: "op-2",
};
const changed = {
  type: "operation.changed",
  id: "op-1",
  kind: "data_export",
  state: "failed",
  progress: 0.5,
  progress_note: "2 of 4 tables",
  error_code: "no_lane",
};
const most = Number.MAX_SAFE_INTEGER;
const aTime = `an integer from ${-most} to ${most}`;
const aState = `one of ${["queued", "running", "waiting", "unconfirmed", "succeeded", "failed", "cancelled", "interrupted"].map((state) => JSON.stringify(state)).join(", ")}`;
const aCode = `one of ${errorCodes.map((code) => JSON.stringify(code)).join(", ")}`;

test("R2.16: an operation and its event read as written, with every field and with each that may be null", () => {
  const bare = { job_id: null, application_id: null, contact_id: null, progress: null, progress_note: null, error_code: null, started_at: null, finished_at: null, retried_as: null };
  for (const written of [operation, { ...operation, ...bare }]) {
    expect(readOperation(written, "", fail)).toStrictEqual(written);
  }
  for (const written of [changed, { ...changed, progress: null, progress_note: null, error_code: null }]) {
    expect(readEvent(written, "", fail)).toStrictEqual(written);
  }
});

test.each([
  ["id", 1, "a string"],
  ["kind", null, "a string"],
  ["state", "paused", aState],
  ["requested_by", "casey", 'one of "user", "agent", "schedule", "app"'],
  ["job_id", 1, "a string"],
  ["application_id", 1, "a string"],
  ["contact_id", 1, "a string"],
  ["progress", "half", "a number"],
  ["progress_note", 1, "a string"],
  ["error_code", "out_of_luck", aCode],
  ["created_at", null, aTime],
  ["started_at", "2", aTime],
  ["finished_at", 1.5, aTime],
  ["retried_as", 2, "a string"],
  ["title", "x", "no such field"],
])("R2.16: an operation whose %s is %j is refused by the field's name", (field, value, expected) => {
  expect(() => readOperation({ ...operation, [field]: value }, "", fail)).toThrow(new Error(`${field}: ${expected}`));
});

test.each([
  ["type", "operation.lost", 'one of "operation.changed", "browser.status_changed", "applications.changed", "browser.pages_changed", "chat.changed", "people.changed", "settings.changed"'],
  ["id", 1, "a string"],
  ["kind", null, "a string"],
  ["state", "paused", aState],
  ["progress", "half", "a number"],
  ["progress_note", 1, "a string"],
  ["error_code", "out_of_luck", aCode],
  ["title", "x", "no such field"],
])("R2.16: an operation.changed whose %s is %j is refused by the field's name", (field, value, expected) => {
  expect(() => readEvent({ ...changed, [field]: value }, "event", fail)).toThrow(new Error(`event.${field}: ${expected}`));
});

test.each(["created_at", "started_at", "finished_at"])("R2.16: %s takes each whole number that JSON holds exactly, and no other", (field) => {
  for (const held of [-most, most]) {
    expect(readOperation({ ...operation, [field]: held }, "", fail)).toHaveProperty(field, held);
  }
  for (const lost of [-most - 1, most + 1]) {
    expect(() => readOperation({ ...operation, [field]: lost }, "", fail)).toThrow(new Error(`${field}: ${aTime}`));
  }
});

test("R2.16: a page of operations reads as written, and a broken operation is named by its place", () => {
  for (const page of [{ total: 0, operations: [] }, { total: 4294967295, operations: [operation, { ...operation, id: "op-2" }] }]) {
    expect(readOperations(page, "", fail)).toStrictEqual(page);
  }
  for (const [page, refused] of [
    [{ total: 2, operations: [operation, { ...operation, id: 2 }] }, "operations[1].id: a string"],
    [{ total: 1, operations: operation }, "operations: a list"],
    [{ total: -1, operations: [] }, "total: an integer from 0 to 4294967295"],
    [{ total: 0, operations: [], next: 1 }, "next: no such field"],
  ]) {
    expect(() => readOperations(page, "", fail)).toThrow(new Error(String(refused)));
  }
});

test.each([
  ["no field", {}],
  ["each field", { kind: "data_export", states: ["queued", "running"], offset: 50, limit: 255 }],
  ["each field null", { kind: null, states: null, offset: null, limit: null }],
])("R2.16: what operations.list is asked reads as written with %s, and a field it leaves out stays absent", (_kind, asked) => {
  expect(readListInput(asked, "input", fail)).toStrictEqual(asked);
});

test.each([
  [{ kind: 1 }, "input.kind: a string"],
  [{ states: "queued" }, "input.states: a list"],
  [{ states: ["paused"] }, `input.states[0]: ${aState}`],
  [{ offset: -1 }, "input.offset: an integer from 0 to 4294967295"],
  [{ limit: 256 }, "input.limit: an integer from 0 to 255"],
  [{ page: 2 }, "input.page: no such field"],
])("R2.16: operations.list asked with %j is refused by the field's name", (asked, refused) => {
  expect(() => readListInput(asked, "input", fail)).toThrow(new Error(refused));
});

test("R2.16: an action on 1 operation takes its id and nothing else", () => {
  expect(readOperationInput({ id: "op-1" }, "input", fail)).toStrictEqual({ id: "op-1" });
  expect(() => readOperationInput({}, "input", fail)).toThrow(new Error("input.id: a string"));
  expect(() => readOperationInput({ id: "op-1", kind: "scan" }, "input", fail)).toThrow(new Error("input.kind: no such field"));
});

test("R2.16: each of the 8 states and the 4 requesters reads back", () => {
  for (const state of ["queued", "running", "waiting", "unconfirmed", "succeeded", "failed", "cancelled", "interrupted"]) {
    expect(readOperationState(state, "", fail)).toBe(state);
  }
  for (const requester of ["user", "agent", "schedule", "app"]) {
    expect(readRequestedBy(requester, "", fail)).toBe(requester);
  }
});

test("R4.1: an imported resume is read with its warnings, and a bad warning is named by its place", () => {
  const read = readOutput["resume.import"];
  const warnings = [{ code: "no_phone", line: null }, { code: "job_no_dates", line: 11 }];
  const resume = { markdown: "# Ada Example\n", format: "txt", warnings };
  expect(read(resume, fail)).toStrictEqual(resume);
  expect(() => read({ ...resume, warnings: [...warnings, { code: "no_phone" }] }, fail)).toThrow("warnings[2].line: an integer");
  expect(() => read({ ...resume, warnings: null }, fail)).toThrow("warnings: a list");
});
