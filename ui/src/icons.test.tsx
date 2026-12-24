/** @vitest-environment jsdom */
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { drawings, Icon, type IconName } from "./icons";

test.each(Object.keys(drawings) as IconName[])("the %s icon draws lines a screen reader skips", (name) => {
  const drawing = new DOMParser().parseFromString(renderToStaticMarkup(<Icon name={name} size={17} />), "text/html").querySelector("svg");
  expect(drawing?.getAttribute("aria-hidden")).toBe("true");
  expect(drawing?.getAttribute("width")).toBe("17");
  expect(drawing?.childElementCount).toBeGreaterThan(0);
});
