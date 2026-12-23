import { fileURLToPath } from "node:url";
import { ESLint } from "eslint";
import { expect, test } from "vitest";

const eslint = new ESLint({ cwd: fileURLToPath(new URL("../..", import.meta.url)) });

async function b4(filePath, code) {
  const [result] = await eslint.lintText(code, { filePath });
  const fatal = result.messages.filter((message) => message.fatal);
  if (fatal.length > 0) {
    throw new Error(`${filePath} did not parse: ${fatal.map((message) => message.message).join(", ")}`);
  }
  return result.messages.filter((message) => message.message.includes("ban B4:")).map((message) => message.ruleId);
}

const product = "ui/src/screens/about.ts";
const client = "ui/src/api/client.ts";
const unitTest = "ui/src/screens/about.test.ts";

test.each([
  ["a static import", 'import { invoke } from "@tauri-apps/api/core";'],
  ["an import by a path into node_modules", 'import { invoke } from "../../../node_modules/@tauri-apps/api/core.js";'],
  ["an import from pnpm's store", 'import { invoke } from "../../node_modules/.pnpm/@tauri-apps+api@2.13.0/node_modules/@tauri-apps/api/core.js";'],
  ["a dynamic import by a path into node_modules", 'await import("/node_modules/@tauri-apps/api/core.js");'],
  ["a re-export by a path into node_modules", 'export { invoke } from "../../node_modules/@tauri-apps/api/core.js";'],
  ["a Vite glob of Tauri", 'import.meta.glob("/node_modules/@tauri-apps/api/core.js", { eager: true });'],
  ["a Vite glob of any files", 'export const screens = import.meta.glob("./screens/*.ts");'],
  ["an import by a variable", 'const spec = "@tauri-apps/api/core";\nawait import(spec);'],
  ["an import by a template literal", "await import(`@tauri-apps/api/core`);"],
  ["an import by a built template literal", 'const part = "core";\nawait import(`@tauri-apps/api/${part}`);'],
  ["a require", 'require("@tauri-apps/api/core");'],
  ["a require passed on", 'const load = require;\nload("@tauri-apps/api/core");'],
  ["Tauri's internals through window", 'window.__TAURI_INTERNALS__.invoke("dispatch", {});'],
  ["Tauri's internals as a global", '__TAURI_INTERNALS__.invoke("dispatch", {});'],
  ["Tauri's global by a string", 'window["__TAURI__"].core.invoke("dispatch", {});'],
  ["Tauri's global by a template literal", "window[`__TAURI__`].core.invoke(\"dispatch\", {});"],
  ["a check for Tauri's internals", 'export const inTauri = "__TAURI_INTERNALS__" in window;'],
  ["a type for Tauri's internals", "declare global {\n  interface Window {\n    __TAURI_INTERNALS__?: unknown;\n  }\n}\nexport {};"],
  ["Tauri's internals by a joined string", 'window["__TAURI_" + "INTERNALS__"];'],
  ["a global by a built template literal", 'const part = "INTERNALS";\nwindow[`__TAURI_${part}__`];'],
  ["a global by a variable through a cast", 'declare const key: string;\n(window as unknown as Record<string, unknown>)[key];'],
  ["a global by a variable through globalThis", "declare const key: string;\nglobalThis[key];"],
  ["a global by a variable through self", "declare const key: string;\nself[key];"],
  ["the global object under another name", "export const page = window;"],
  ["the global object passed on", "declare const key: string;\nReflect.get(window, key);"],
  ["the global object taken apart", "declare const key: string;\nexport const { [key]: tauri } = window;"],
  ["the global object in a shorthand property", "export const scope = { globalThis };"],
  ["an import from a test file",'import { around } from "./hide.test";'],
  ["an import from a test file by its extension", 'import { around } from "./hide.test.ts";'],
  ["a re-export of a test file", 'export * from "./hide.test";'],
  ["a dynamic import of a test file", 'await import("./hide.test");'],
])("ban B4: %s in a product file fails", async (_way, code) => {
  expect(await b4(product, code)).not.toEqual([]);
});

test.each([
  ["an import by a variable", 'const spec = "./fixtures";\nawait import(spec);'],
  ["a require", 'require("./fixtures");'],
  ["Tauri's internals", 'window.__TAURI_INTERNALS__.invoke("dispatch", {});'],
  ["a Vite glob", 'import.meta.glob("./fixtures/*.json", { eager: true });'],
])("ban B4: %s in a test file fails, since only the client reaches Tauri", async (_way, code) => {
  expect(await b4(unitTest, code)).not.toEqual([]);
});

test.each([
  ["an import by a variable", 'const spec = "@tauri-apps/api/core";\nawait import(spec);'],
  ["a require", 'require("@tauri-apps/api/core");'],
  ["an import from a test file", 'import { around } from "./client.test";'],
])("ban B4: %s in the client fails", async (_way, code) => {
  expect(await b4(client, code)).not.toEqual([]);
});

test.each([
  [client, "Tauri's import", 'import { invoke } from "@tauri-apps/api/core";'],
  [client, "Tauri's internals", 'window.__TAURI_INTERNALS__.invoke("dispatch", {});'],
  [unitTest, "Tauri's mocks", 'import { mockIPC } from "@tauri-apps/api/mocks";'],
  [product, "a module whose path holds tauri-apps", 'import { latest } from "./tauri-apps/api-notes";\nimport { other } from "./my@tauri-apps/api";'],
  [product, "a property named glob", "const files = { glob: true };\nfiles.glob = false;\nexport const url = import.meta.url;"],
  [unitTest, "another test file", 'import { around } from "./helpers.test";'],
  [product, "a literal dynamic import", 'await import("./screens/settings");'],
  [product, "a module whose name holds test", 'import { latest } from "./latest";\nimport { contest } from "./contest";'],
  [product, "a property named require", "const rules = { require: true };\nrules.require = false;"],
  [product, "the global object before a dot", 'window.addEventListener("resize", () => {});\nexport const id = globalThis.crypto.randomUUID();'],
  [product, "the global object before a literal key", 'export const href = window["location"].href;'],
  [product, "a property named window or self", "export const retry = { window: 5, self: false };\nretry.window = retry.self ? 1 : 2;"],
  [product, "a type member named window or self, as types.ts would write it", "export interface Retry {\n  window: number;\n  self: boolean;\n}"],
  [client, "a read of the global object by a variable","declare const key: string;\nexport const found = window[key];"],
  [unitTest, "a stub of window", 'vi.stubGlobal("window", globalThis);'],
])("ban B4: %s keeps %s", async (filePath, _what, code) => {
  expect(await b4(filePath, code)).toEqual([]);
});
