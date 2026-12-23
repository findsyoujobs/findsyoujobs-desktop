import { expect, test } from "vitest";
import config, { mutate } from "../.github/stryker.config.mjs";

const TESTS = "!ui/src/**/*.test.{ts,tsx}";

test("a full run mutates every UI source file but the tests", () => {
  expect(mutate(undefined)).toEqual(["ui/src/**/*.{ts,tsx}", TESTS]);
});

test("a pull request run mutates only its changed files", () => {
  expect(mutate("ui/src/App.tsx ui/src/title.test.ts ui/src/main.tsx")).toEqual([
    "ui/src/App.tsx",
    "ui/src/title.test.ts",
    "ui/src/main.tsx",
    TESTS,
  ]);
});

test("no UI source file is kept from mutation", () => {
  expect(config.mutate.filter((pattern) => pattern.startsWith("!"))).toEqual([TESTS]);
  expect(config).not.toHaveProperty("ignoreStatic");
  expect(config).not.toHaveProperty("mutator");
});

test("a changed file that no test imports still has its mutants counted", () => {
  expect(config.vitest.related).toBe(false);
  expect(config).not.toHaveProperty("allowEmpty");
});

test("1 surviving mutant fails the run", () => {
  expect(config.thresholds).toEqual({ high: 100, low: 100, break: 100 });
});

test("the run writes the JSON report that mutation_check.py reads", () => {
  expect(config.reporters).toContain("json");
  expect(config.jsonReporter).toEqual({ fileName: "reports/mutation/mutation.json" });
});

test("a mutant is tried on the tests under ui/src, because a test in ui/scripts reads the source files that StrykerJS rewrites", () => {
  expect(config.vitest.dir).toBe("ui/src");
});
