import { readFileSync } from "node:fs";
import { expect, test } from "vitest";
import { drawings } from "../src/icons.tsx";

const spec = readFileSync(new URL("../../coding-agent/specs/ui.md", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const names = /The set holds these names:\n\n\s*([\w, ]+)\./.exec(spec)?.[1]?.split(", ");

test("the icon set holds the names of ui.md section 3.4, and no other", () => {
  expect(names).toHaveLength(65);
  expect(Object.keys(drawings).sort()).toEqual(names?.sort());
});
