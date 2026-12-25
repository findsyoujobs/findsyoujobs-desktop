import { globSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import { boards } from "../src/discover/words.ts";

const sources = fileURLToPath(new URL("../../crates/sources/src/sources", import.meta.url));

test("the UI has a name for every kind of job board the core reads, and for no other", () => {
  const files = globSync("*.rs", { cwd: sources }).map((file) => readFileSync(`${sources}/${file}`, "utf8"));
  const names = files.flatMap((text) => [...text.matchAll(/^ {4}name: "(\w+)",/gm)].map(([, name]) => name));
  expect(names.length).toBeGreaterThan(5);
  expect(Object.keys(boards).sort()).toEqual(names.sort());
});
