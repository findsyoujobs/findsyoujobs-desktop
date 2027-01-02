import { readdirSync, readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";

const locales = new URL("../src/i18n/locales/", import.meta.url);
const schema = JSON.parse(readFileSync(new URL("../src/api/schema.json", import.meta.url), "utf8"));
const codes = ["en", "de", "es", "fr", "hi", "it", "ja", "nl", "pl", "pt", "ru", "zh", "ar"];

const sameInEnglish = {
  "activity.action.message": ["fr"],
  "activity.head.action": ["fr"],
  "applicant.email": ["it"],
  "applicant.github": codes,
  "applicant.linkedin": codes,
  "applicant.links": ["de", "nl", "pt"],
  "applicant.website": ["de", "nl"],
  "applications.by.agent": codes,
  "applications.by.app": ["de", "pl"],
  "applications.mail.code": ["de", "fr", "nl"],
  "about.version": ["de", "fr"],
  "about.licence": ["fr"],
  "about.licence_name": codes,
  "discover.not_read.sources_one": ["fr"],
  "discover.not_read.sources_other": ["fr"],
  "casey.actions_one": ["fr"],
  "casey.actions_other": ["fr"],
  "casey.chats": ["de"],
  "casey.level.autopilot": ["de", "pl"],
  "discover.filters": ["nl"],
  "discover.missing_country": codes.filter((code) => code !== "fr"),
  "discover.referrer.name": ["de"],
  "discover.workplace.hybrid": ["de"],
  "general.system": ["de"],
  "mailbox.form.port": ["de", "fr", "pl"],
  "models.details": ["de", "nl"],
  "onboarding.optional": ["de"],
  "models.name.agy": codes,
  "models.name.claude": codes,
  "models.name.grok": codes,
  "models.name.opencode": codes,
  "models.name.openrouter": codes,
  "models.name.zai": codes,
  "models.name.zai-coding": codes,
  "models.work.chat": codes,
  "onboarding.step.chrome": codes,
  "onboarding.step.people": codes,
  "referrals.head.person": ["de"],
  "referrals.meter.messages": ["fr"],
  "referrals.settings.limit_in.week": ["nl"],
  "row.live": ["de"],
  "row.page": ["fr"],
  "settings.general": ["es"],
  "settings.mailbox": ["nl"],
  "wanted.boards.sources": ["fr"],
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

/** The keys of a language: those of English, and 1 for each other plural form that the language has of a counted word. */
function keysOf(code) {
  const forms = new Intl.PluralRules(code).resolvedOptions().pluralCategories;
  const keys = [...texts("en").keys()];
  const counted = keys.filter((key) => key.endsWith("_other")).map((key) => key.slice(0, -"other".length));
  return [...new Set([...keys, ...counted.flatMap((word) => forms.map((form) => word + form))])].sort();
}

function placeholders(text) {
  return [...text.matchAll(/\{\{(.*?)\}\}/g)].map(([, name]) => name).sort();
}

test("R1.5: there is 1 locale file for each language the core offers", () => {
  expect(schema.$defs.Language.enum).toEqual(codes);
  expect(readdirSync(locales).sort()).toEqual(codes.map((code) => `${code}.json`).sort());
});

describe.each(codes)("R1.5: %s.json", (code) => {
  test("holds every key English holds, every plural form of its own, and no other", () => {
    expect([...texts(code).keys()].sort()).toEqual(keysOf(code));
  });

  test("holds words for every key, with no space at either end", () => {
    expect([...texts(code)].filter(([, text]) => text === "" || text !== text.trim())).toEqual([]);
  });

  test("keeps each sentence's placeholders", () => {
    const english = texts("en");
    const wrong = [...texts(code)].filter(([key, text]) => {
      const same = english.get(key) ?? english.get(key.replace(/_[a-z]+$/, "_other"));
      return String(placeholders(text)) !== String(placeholders(same));
    });
    expect(wrong).toEqual([]);
  });

  test("holds words for every error code of the core", () => {
    expect(Object.keys(words(code).error).sort()).toEqual([...schema.$defs.ErrorCode.enum, "unexpected"].sort());
  });

  test("R1.20: names a Mac only for macOS", () => {
    const named = [...texts(code)].filter(([, text]) => /\bMac/.test(text)).map(([key]) => key);
    expect(named.sort()).toEqual(["about.system.macos", "onboarding.chrome.found.macos", "onboarding.chrome.missing.macos", "settings.computer.macos"]);
  });
});

test.each(codes.slice(1))("R1.5: %s.json leaves nothing in English but the words it shares with it", (code) => {
  const english = texts("en");
  const left = [...texts(code)].filter(([key, text]) => text === english.get(key)).map(([key]) => key);
  const shared = Object.keys(sameInEnglish).filter((key) => sameInEnglish[key].includes(code));
  expect(left.sort()).toEqual(shared.sort());
});

test("in Arabic a sentence sets a person's name apart, so the full stop of \"Arun M.\" stays at the end of the name", () => {
  const named = ["discover.referrer.title", "applications.history.replied.yes", "applications.history.replied.no", "applications.history.replied.other", "referrals.account.named", "referrals.ended.reply", "referrals.card.follows", "referrals.foot.pending_line", "referrals.settings.connected"];
  const arabic = texts("ar");
  expect(named.filter((key) => !arabic.get(key)?.includes("\u2068{{name}}\u2069"))).toEqual([]);
});
