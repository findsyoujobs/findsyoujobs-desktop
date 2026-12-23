import { expect, test } from "vitest";
import tauri from "../../crates/app/tauri.conf.json";
import vite from "../vite.config";

test("the UI dev server holds port 1520 and the Tauri window loads it", () => {
  expect(vite.server).toMatchObject({ port: 1520, strictPort: true });
  expect(tauri.build.devUrl).toBe(`http://localhost:${vite.server?.port}`);
});
