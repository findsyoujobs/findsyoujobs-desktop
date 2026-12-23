import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { App } from "./App";

test("the app frame is 1 main landmark with no text", () => {
  const html = renderToStaticMarkup(<App />);
  expect(html).toMatch(/^<main\b[^>]*><\/main>$/);
});
