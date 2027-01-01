import { globSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";
import { expect, test } from "vitest";

const root = fileURLToPath(new URL("../../", import.meta.url));
const drawings = ["ui/src/Casey.tsx"];
const wordmark = ["finds you jobs", "."];
const spokenAttributes = ["alt", "aria-description", "aria-label", "aria-roledescription", "aria-valuetext", "label", "placeholder", "title"];

function read(file) {
  return readFileSync(path.join(root, file), "utf8").replaceAll("\r\n", "\n");
}

function components() {
  return globSync("ui/src/**/*.tsx", { cwd: root })
    .map((file) => file.replaceAll("\\", "/"))
    .filter((file) => !file.endsWith(".test.tsx"));
}

function specTokens() {
  const [, table] = read("coding-agent/specs/ui.md").split("### 3.1 Color\n");
  const rows = table.split("**Flags.**")[0].matchAll(/^\| `(\w+)` \| `([^`]+)` \| `([^`]+)` \|/gm);
  return [...rows].map(([, name, light, dark]) => ({ name, light, dark }));
}

const families = { Size: "text", "Line height": "leading", "Letter spacing": "tracking", Weight: "font-weight" };

/** The steps of ui.md section 3.2, such as { text: { "14.5": 14.5 } }. A step with no name goes by its value. */
function specSteps() {
  const [, table] = read("coding-agent/specs/ui.md").split("| Step | Values |\n");
  const rows = table.split("\n\n")[0].matchAll(/^\| ([A-Z][a-z ]+)(?:, in px)? \| (.+) \|$/gm);
  return Object.fromEntries([...rows].map(([, row, steps]) => [families[row], Object.fromEntries(steps.split(", ").map((step) => [step.split(" ")[0], Number.parseFloat(step.split(" ").at(-1))]))]));
}

function themeSteps(family) {
  const steps = read("ui/src/index.css").matchAll(new RegExp(`^ {2}--${family}-([\\w]+): (.+);$`, "gm"));
  return Object.fromEntries([...steps].map(([, name, value]) => [name.replace("_", "."), Number.parseFloat(value)]));
}

function declared(selector) {
  const css = read("ui/src/tokens.css");
  const start = css.indexOf(`${selector} {`);
  expect(start, `tokens.css has no ${selector}`).toBeGreaterThan(-1);
  const block = css.slice(start, css.indexOf("\n}", start));
  return Object.fromEntries([...block.matchAll(/^ {2}--(\w+): (.+);$/gm)].map(([, name, value]) => [name, value]));
}

function channels(color) {
  const hex = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
  if (hex !== null) {
    return [...hex.slice(1).map((pair) => Number.parseInt(pair, 16)), 1];
  }
  const rgba = /^rgba\((\d+),(\d+),(\d+),(\.\d+)\)$/.exec(color);
  if (rgba !== null) {
    return rgba.slice(1).map(Number);
  }
  throw new Error(`${color} is neither #rrggbb nor rgba(r,g,b,.a)`);
}

function over(color, base) {
  const [red, green, blue, alpha] = channels(color);
  const [baseRed, baseGreen, baseBlue] = base;
  return [
    [red, baseRed],
    [green, baseGreen],
    [blue, baseBlue],
  ].map(([top, under]) => top * alpha + under * (1 - alpha));
}

function luminance(rgb) {
  const [red, green, blue] = rgb.map((channel) => {
    const share = channel / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

function contrast(one, other) {
  const [low, high] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
}

function visit(node, see) {
  see(node);
  ts.forEachChild(node, (child) => visit(child, see));
}

function literals(file) {
  const found = [];
  const source = ts.createSourceFile(file, read(file), ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  function strings(node) {
    visit(node, (inner) => {
      if (ts.isStringLiteralLike(inner) || ts.isTemplateHead(inner)) found.push(inner.text);
    });
  }
  visit(source, (node) => {
    if (ts.isJsxText(node) && node.text.trim() !== "") found.push(node.text.trim());
    if (ts.isJsxExpression(node) && !ts.isJsxAttribute(node.parent) && node.expression !== undefined && ts.isStringLiteralLike(node.expression)) {
      found.push(node.expression.text);
    }
    if (ts.isJsxAttribute(node) && spokenAttributes.includes(node.name.getText()) && node.initializer !== undefined && ts.isStringLiteral(node.initializer)) {
      strings(node.initializer);
    }
  });
  return found;
}

test("the tokens are the ones of ui.md section 3.1, value for value, in light and dark", () => {
  const tokens = specTokens();
  expect(tokens).toHaveLength(41);
  expect(declared(":root")).toEqual(Object.fromEntries(tokens.map(({ name, light }) => [name, light])));
  expect(declared(':root[data-theme="dark"]')).toEqual(Object.fromEntries(tokens.map(({ name, dark }) => [name, dark])));
});

test("every token has a Tailwind name, and Tailwind's own palette is gone", () => {
  const css = read("ui/src/index.css");
  const named = specTokens().map(({ name }) => name);
  expect(named.filter((name) => !css.includes(`  --color-${name}: var(--${name});`) && !css.includes(`  --shadow-${name}: var(--${name});`))).toEqual([]);
  expect(css).toContain("  --color-*: initial;");
  expect(css).toContain("  --shadow-*: initial;");
});

test("the type steps are the ones of ui.md section 3.2, and Tailwind's own are gone", () => {
  const spec = specSteps();
  expect(Object.keys(spec)).toEqual(Object.values(families));
  expect(Object.fromEntries(Object.keys(spec).map((family) => [family, themeSteps(family)]))).toEqual(spec);
  expect(Object.keys(spec).filter((family) => !read("ui/src/index.css").includes(`  --${family}-*: initial;`))).toEqual([]);
});

test("no component sets a font, a size, a line height, a letter spacing or a weight outside the steps of ui.md section 3.2", () => {
  const { text, leading, tracking, "font-weight": weight } = specSteps();
  const colors = [...specTokens().map(({ name }) => name), "white"];
  const known = {
    text: [...Object.keys(text), ...colors, "start", "center", "end"],
    leading: Object.keys(leading),
    tracking: Object.keys(tracking),
    font: [...Object.keys(weight), "mono", "wordmark"],
  };
  const styles = /(?<![\w-])(?:(text|leading|tracking|font)-(\[[^\]]*\]|[\w.]*\w)|(?:fontSize|fontFamily|fontWeight|lineHeight|letterSpacing)\b)/g;
  const files = globSync("ui/src/**/*.{ts,tsx}", { cwd: root }).map((file) => file.replaceAll("\\", "/"));
  const found = files.filter((file) => ![".test.", "/i18n/", "/tests/"].some((part) => file.includes(part))).flatMap((file) => [...read(file).matchAll(styles)].map(([style, family, step]) => ({ file, style, isKnown: known[family]?.includes(step) ?? false })));
  expect(found.length).toBeGreaterThan(300);
  expect(found.filter(({ isKnown }) => !isKnown).map(({ file, style }) => `${file}: ${style}`)).toEqual([]);
});

test("the app bundles a font file for each weight, and a text that names no weight is 400", () => {
  const css = read("ui/src/index.css");
  const weights = Object.values(specSteps()["font-weight"]);
  expect(weights.filter((weight) => !css.includes(`@import "@fontsource/plus-jakarta-sans/${weight}.css";`))).toEqual([]);
  expect(/^ {2}html \{[^}]*\}/m.exec(css)?.[0]).toContain("font-weight: 400;");
});

test("ui.md section 3.3: a scroll bar is clear at rest, and its colour follows the theme the app has now", () => {
  const css = read("ui/src/index.css");
  const bars = [...css.matchAll(/^([^\s{}][^{}]*scrollbar[^{}]*) \{([^}]*)\}/gm)].map(([, selector, rules]) => [selector, rules]);
  expect(bars.map(([selector]) => selector)).toEqual(["::-webkit-scrollbar", "::-webkit-scrollbar-thumb"]);
  expect(bars[1][1]).toContain("background: color-mix(in srgb, var(--ringStrong) calc(var(--bar) * 100%), transparent) content-box;");
  expect(bars[1][1]).toContain("min-width: 36px;\n  min-height: 36px;\n  border: 3px solid transparent;");
  expect(css).toContain("@property --bar {\n  syntax: \"<number>\";\n  inherits: true;\n  initial-value: 0;\n}");
  expect(css).toContain("  * {\n    --bar: 0;\n  }");
});

test("ui.md section 7: a hint stays hidden for half a second after the pointer comes", () => {
  const css = read("ui/src/index.css");
  expect(css).toMatch(/^ {2}\.after-a-rest \{\n {4}animation: rest \.5s;\n {2}\}$/m);
  expect(css).toContain("@keyframes rest {\n  from,\n  to {\n    visibility: hidden;\n  }\n}");
});

test("ui.md section 3.3: every area that scrolls up and down keeps the strip of its bar free", () => {
  const files = components();
  expect(read("ui/src/index.css")).toContain("@utility scroll-pane {\n  overflow-y: scroll;\n}");
  expect(files.flatMap((file) => [...read(file).matchAll(/(?<![\w-])overflow-(?:y-)?(?:auto|scroll)\b/g)].map(([style]) => `${file}: ${style}`))).toEqual([]);
  expect(files.filter((file) => /(?<![\w-])scroll-pane\b/.test(read(file))).length).toBeGreaterThan(5);
});

test.each([
  ["body text", "ink", ["bg", "panel", "navSel", "segOn", "fill"]],
  ["an item that is not chosen", "ink2", ["bg", "panel", "fill"]],
  ["a chosen item", "accText", ["navSel", "bg"]],
  ["a chosen chip of Job search in Settings", "ink", ["panel/accSoft"]],
  ["a chosen section", "accText", ["panel/accSoft"]],
  ["a second line", "ink3", ["bg", "panel"]],
  ["the label of the rows that the app works on", "blueInk", ["bg"]],
  ["a group label in the Settings nav", "mute", ["panel"]],
  ["the saved pill", "goodInk", ["bg/goodSoft"]],
  ["the resume check's title", "warnInk", ["bg/warnSoft"]],
  ["a line the resume check quotes", "ink3", ["bg/warnSoft", "panel/warnSoft"]],
  ["the bar over a file the app read", "ink2", ["bg/accSoft"]],
  ["the words on a resume's page", "ink2", ["panel"]],
  ["a failure's title", "bad", ["bg/badSoft"]],
  ["a failure's line and its code", "ink2", ["bg/badSoft"]],
  ["a primary button", "white", ["acc"]],
  ["the stage and the date on a card", "goodInk", ["panel"]],
  ["the badge of an application the user logged, and who made a change", "ink2", ["panel/fill", "bg/fill"]],
  ["who made a change, for Casey", "accText", ["bg/accSoft"]],
  ["a line of the job search form", "mute", ["panel"]],
  ["a wrong amount of pay", "bad", ["panel"]],
  ["a mail in an application", "ink3", ["bg"]],
  ["a mail that fits no application, or more than 1", "warnInk", ["panel", "bg"]],
  ["a coding test on a card", "warnInk", ["panel"]],
  ["a mailbox that waits for the user's pick", "warnInk", ["panel/warnSoft"]],
  ["the lines of the selected job", "ink2", ["panel/rowSel"]],
  ["the line of a resume file and of Google Chrome", "ink3", ["listBg"]],
  ["the label of a great score", "goodInk", ["bg"]],
  ["the label of a good score", "warnInk", ["bg"]],
  ["the label of a weak score", "bad", ["bg"]],
  ["the spend of a plan", "accText", ["panel"]],
  ["the note under the app password", "ink3", ["panel/listBg", "bg/listBg"]],
  ["the help for an app password", "accText", ["panel/listBg", "bg/listBg"]],
  ["the labels of the form that connects a mailbox", "ink2", ["panel/listBg", "bg/listBg"]],
  ["a provider that is not set up or not tested", "ink2", ["panel/fill"]],
  ["a provider that works", "goodInk", ["panel", "panel/goodSoft"]],
  ["a provider that does not work", "bad", ["panel", "panel/badSoft"]],
  ["Casey's header and a note in its chat", "mute", ["win", "panel"]],
  ["a time and a count in Casey's list", "ink3", ["listBg"]],
  ["a message of the user's to Casey", "white", ["mine"]],
  ["the level that Casey has", "accText", ["win/accSoft"]],
  ["what stops Casey", "ink3", ["win/warnSoft"]],
  ["a key that the provider refused Casey", "bad", ["win/badSoft"]],
  ["what the user said to Casey", "white", ["mine"]],
  ["what Casey said", "ink", ["bubble"]],
  ["a line beside Casey's chat", "mute", ["win"]],
  ["that the user stopped Casey", "ink3", ["win"]],
  ["what a nudge opens", "accText", ["win"]],
  ["why a message did not go out", "bad", ["win"]],
  ["how many chats are unread", "panel", ["bad"]],
])("R1.18: %s keeps a contrast of 4.5 in light and dark", (_what, text, backgrounds) => {
  for (const selector of [":root", ':root[data-theme="dark"]']) {
    const tokens = { ...declared(selector), white: "#ffffff" };
    for (const layers of backgrounds) {
      const behind = layers.split("/").reduce((base, layer) => over(tokens[layer], base), [0, 0, 0]);
      expect(contrast(over(tokens[text], behind), behind), `${text} on ${layers} in ${selector}`).toBeGreaterThanOrEqual(4.5);
    }
  }
});

test("no component holds a word a user reads or hears", () => {
  const found = components().flatMap((file) => literals(file).map((text) => ({ file, text })));
  expect(found.filter(({ file, text }) => file !== "ui/src/Wordmark.tsx" || !wordmark.includes(text))).toEqual([]);
  expect(found.map(({ text }) => text)).toEqual(wordmark);
});

test("no component writes a raw colour, outside the drawing of Casey", () => {
  const raw = components()
    .filter((file) => !drawings.includes(file))
    .flatMap((file) => [...read(file).matchAll(/#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab|color-mix)\(/gi)].map(([color]) => `${file}: ${color}`));
  expect(components().length).toBeGreaterThan(3);
  expect(raw).toEqual([]);
});

test("every style follows the reading direction, so Arabic mirrors", () => {
  const sided = /(?<![\w-])-?(?:m[lr]|p[lr]|left|right|border-[lr]|rounded-(?:[lr]|[tb][lr])|text-(?:left|right)|float-(?:left|right)|scroll-[mp][lr])(?:-|(?=["'\s`]))|\b(?:margin|padding|border)(?:-l|L|-r|R)(?:eft|ight)\b/g;
  const files = [...components(), ...globSync("ui/src/**/*.css", { cwd: root })];
  expect(files.flatMap((file) => [...read(file).matchAll(sided)].map(([style]) => `${file}: ${style}`))).toEqual([]);
});

test("THIRD_PARTY_NOTICES.md names both fonts, at the versions the app bundles", () => {
  const { dependencies } = JSON.parse(read("package.json"));
  const notices = read("THIRD_PARTY_NOTICES.md");
  for (const font of ["@fontsource/plus-jakarta-sans", "@fontsource/fredoka"]) {
    expect(notices).toContain(`\`${font}\` ${dependencies[font]}`);
  }
  expect(notices).toContain("SIL Open Font License 1.1");
});
