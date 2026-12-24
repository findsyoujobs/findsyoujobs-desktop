import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { afterAll, expect, test } from "vitest";

const ui = fileURLToPath(new URL("..", import.meta.url));
const out = mkdtempSync(path.join(tmpdir(), "findsyoujobs-ui-build-"));
await build({ root: ui, configFile: path.join(ui, "vite.config.ts"), logLevel: "silent", build: { outDir: out, emptyOutDir: true } });

const assets = path.join(out, "assets");
const css = readdirSync(assets)
  .filter((file) => file.endsWith(".css"))
  .map((file) => readFileSync(path.join(assets, file), "utf8"))
  .join("\n");
const packages = ["plus-jakarta-sans", "fredoka"];

function source(asset) {
  const name = asset.replace(/-[\w-]{8}(\.woff2?)$/, "$1");
  const family = packages.find((font) => name.startsWith(`${font}-`));
  return readFileSync(fileURLToPath(new URL(`../../node_modules/@fontsource/${family}/files/${name}`, import.meta.url)));
}

afterAll(() => {
  rmSync(out, { recursive: true });
});

test("the built page loads every font from its own file, and inlines none in its CSS", () => {
  expect(css).not.toContain("url(data:");
  const loaded = [...css.matchAll(/url\(\/assets\/([^)]+\.woff2?)\)/g)].map(([, asset]) => asset);
  expect(new Set(loaded.map((asset) => packages.find((font) => asset.startsWith(`${font}-`))))).toEqual(new Set(packages));
  expect(loaded.length).toBeGreaterThan(20);
});

test("the built app holds each font file byte for byte as its package ships it", () => {
  const fonts = readdirSync(assets).filter((file) => /\.woff2?$/.test(file));
  expect(fonts.length).toBeGreaterThan(20);
  expect(fonts.filter((asset) => !source(asset).equals(readFileSync(path.join(assets, asset))))).toEqual([]);
});
