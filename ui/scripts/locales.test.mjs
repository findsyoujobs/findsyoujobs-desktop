import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";

const locales = new URL("../src/i18n/locales/", import.meta.url);
const schema = JSON.parse(readFileSync(new URL("../src/api/schema.json", import.meta.url), "utf8"));
const codes = ["en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"];

const sameInEnglish = {
  "applicant.email": ["it"],
  "applicant.github": codes,
  "applicant.linkedin": codes,
  "applicant.links": ["de", "nl", "pt"],
  "applicant.website": ["de", "nl"],
  "applications.by.agent": codes,
  "applications.by.app": ["de", "pl"],
  "applications.mail.code": ["de", "fr", "nl"],
  "about.version": codes,
  "about.licence": ["fr"],
  "about.licence_name": codes,
  "discover.filters": ["nl"],
  "discover.workplace.hybrid": ["de"],
  "general.system": ["de"],
  "mailbox.form.port": ["de", "fr", "pl"],
  "models.details": ["de", "nl"],
  "models.name.agy": codes,
  "models.name.claude": codes,
  "models.name.grok": codes,
  "models.name.opencode": codes,
  "models.name.openrouter": codes,
  "models.name.zai": codes,
  "models.name.zai-coding": codes,
  "models.work.chat": codes,
  "settings.general": ["es"],
  "settings.mailbox": ["nl"],
};

function words(code) {
  return JSON.parse(readFileSync(new URL(`${code}.json`, locales), "utf8"));
}

function flat(node, at = "") {
  return Object.entries(node).flatMap(([key, value]) => {
    const path = at === "" ? key : `${at}.${key}`;
    return typeof value === "string" ? [[path, value]] : flat(value, path);
  });
}

function texts(code) {
  return new Map(flat(words(code)));
}

function placeholders(text) {
  return [...text.matchAll(/\{\{(.*?)\}\}/g)].map(([, name]) => name).sort();
}

test("R1.5: there is 1 locale file for each language the core offers", () => {
  expect(schema.$defs.Language.enum).toEqual(codes);
  expect(readdirSync(locales).sort()).toEqual(codes.map((code) => `${code}.json`).sort());
});

describe.each(codes)("R1.5: %s.json", (code) => {
  test("holds every key English holds, and no other", () => {
    expect([...texts(code).keys()].sort()).toEqual([...texts("en").keys()].sort());
  });

  test("holds words for every key, with no space at either end", () => {
    expect([...texts(code)].filter(([, text]) => text === "" || text !== text.trim())).toEqual([]);
  });

  test("keeps each sentence's placeholders", () => {
    const found = [...texts(code)].map(([key, text]) => [key, placeholders(text)]);
    expect(found.sort()).toEqual([...texts("en")].map(([key, text]) => [key, placeholders(text)]).sort());
  });

  test("holds words for every error code of the core", () => {
    expect(Object.keys(words(code).error).sort()).toEqual([...schema.$defs.ErrorCode.enum, "unexpected"].sort());
  });

  test("R1.20: names a Mac only for macOS", () => {
    const named = [...texts(code)].filter(([, text]) => /\bMac/.test(text)).map(([key]) => key);
    expect(named.sort()).toEqual(["about.system.macos", "settings.computer.macos"]);
  });
});

test.each(codes.slice(1))("R1.5: %s.json leaves nothing in English but the words it shares with it", (code) => {
  const english = texts("en");
  const left = [...texts(code)].filter(([key, text]) => text === english.get(key)).map(([key]) => key);
  const shared = Object.keys(sameInEnglish).filter((key) => sameInEnglish[key].includes(code));
  expect(left.sort()).toEqual(shared.sort());
});
