// @vitest-environment jsdom
import { test } from "vitest";
import { laidOut } from "./zz-still";
test("still", async () => {
  const html = '<!doctype html><html><head></head><body><p>x</p></body></html>';
  console.log([...(await laidOut(new Map([["a", { width: 300, height: 300, html }]]), () => 1))]);
}, 120_000);
