/** @vitest-environment jsdom */
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test, vi } from "vitest";
import { call } from "../api/client";
import { fakeCore, fakeDisplay, openPage } from "./fakes";

afterEach(() => {
  vi.doUnmock("../main");
  clearMocks();
  vi.unstubAllGlobals();
});

test("the fake core answers app.info, settings.get and app.ready with whole answers the contract takes", async () => {
  mockIPC(fakeCore().answer);
  expect(await call("app.info", {})).toEqual({ version: "0.1.0", data_dir: "/data", os: "macos", arch: "aarch64", build: "release" });
  expect(await call("settings.get", {})).toEqual({ country: "US", language: "en", theme: "system", operations_retention_days: 90, log_retention_days: 30, scoring_cap: 4, spend_limit_month_usd: 25, spend_limit_day_usd: 3, extra_usage_allowed: false, autopilot_apply: true, stops_before_submit: false, human_in_the_loop: true });
  expect(await call("app.ready", {})).toEqual({});
});

test("the fake core keeps what settings.update names, and lists only the updates it was sent", async () => {
  const core = fakeCore();
  mockIPC(core.answer);
  expect(await call("settings.update", { theme: "dark" })).toEqual({ country: "US", language: "en", theme: "dark", operations_retention_days: 90, log_retention_days: 30, scoring_cap: 4, spend_limit_month_usd: 25, spend_limit_day_usd: 3, extra_usage_allowed: false, autopilot_apply: true, stops_before_submit: false, human_in_the_loop: true });
  expect(await call("settings.get", {})).toEqual(core.settings());
  expect(core.updates()).toEqual([{ theme: "dark" }]);
});

test.each(["print", "print and (min-width: 1px)", "(min-width: 1px) and print"])("the fake display refuses the query %s, which it cannot answer", (media) => {
  fakeDisplay();
  expect(() => matchMedia(media).matches).toThrow(`the fake display cannot answer the media query ${media}`);
});

test("the fake display tells only the queries whose answer changed", () => {
  const display = fakeDisplay({ width: 1280 });
  const heard: string[] = [];
  for (const media of ["(min-width: 1180px)", "(prefers-color-scheme: dark)"]) {
    matchMedia(media).addEventListener("change", () => heard.push(media));
  }
  display.change({ width: 1300 });
  expect(heard).toEqual([]);
  display.change({ width: 1024 });
  expect(heard).toEqual(["(min-width: 1180px)"]);
});

test("a fake page starts from index.html, with nothing the last test left on it", async () => {
  vi.doMock("../main", () => ({}));
  document.documentElement.dir = "rtl";
  document.documentElement.dataset["theme"] = "dark";
  await openPage();
  expect([...document.documentElement.attributes].map(({ name, value }) => [name, value])).toEqual([["lang", "en"]]);
  expect(document.title).toBe("Finds you jobs");
  expect(document.getElementById("root")?.childElementCount).toBe(0);
});
