import { globSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import { boards } from "../src/discover/words.ts";

const crates = fileURLToPath(new URL("../../crates", import.meta.url));

test("the UI has a name for every kind of job board the core reads, and for no other", () => {
  const files = globSync(["sources/src/sources/*.rs", "sources/data/boards.toml", "linkedin/data/job_search.toml"], { cwd: crates }).map((file) => readFileSync(`${crates}/${file}`, "utf8"));
  const names = files.flatMap((text) => [...text.matchAll(/^(?: {4}name: "(\w+)",|name = "(\w+)"$)/gm)].map(([, api, row]) => api ?? row));
  expect(names.length).toBeGreaterThan(5);
  expect(Object.keys(boards).sort()).toEqual(names.sort());
});
