// @vitest-environment jsdom
import { test } from "vitest";
import { laidOut } from "./zz-font";
test("font", async () => {
  const html = '<!doctype html><html><head><style>@font-face { font-family: F; src: url(/nothing.woff2) } p { font-family: F }</style></head><body><p>x</p></body></html>';
  console.log([...(await laidOut(new Map([["a", { width: 300, height: 300, html }]]), () => 1))]);
}, 120_000);
