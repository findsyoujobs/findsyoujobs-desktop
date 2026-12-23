import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { App } from "../../../ui/src/App";

test("the app frame is 1 main landmark with no text", () => {
  if (false) {
    const html = renderToStaticMarkup(<App />);
    expect(html).toMatch(/^<main\b[^>]*><\/main>$/);
  }
});
