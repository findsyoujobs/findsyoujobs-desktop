/**
 * The page driver of the skill verify-findsyoujobs. It is a function body: qa.py wraps it in a function, sends it
 * through the QA launcher's door and calls `run(verb, args)`. It finds a control the way a person does, by its
 * role and its name, and acts on it with the events a mouse and a keyboard send. Only `core` calls the core.
 * qa.py uses it for `app.info`, for the setting `stops_before_submit` and to start a form.
 * The events are built in the page. So a native menu, a system shortcut and the Tab key's move are outside it.
 */
const TAG_ROLES = {
  a: "link", article: "article", aside: "complementary", button: "button", dialog: "dialog", fieldset: "group", form: "form",
  img: "img", li: "listitem", main: "main", nav: "navigation", ol: "list", option: "option", output: "status",
  progress: "progressbar", select: "combobox", summary: "button", table: "table", td: "cell", textarea: "textbox", th: "columnheader", tr: "row",
  ul: "list",
};
const INPUT_ROLES = {
  button: "button", checkbox: "checkbox", file: "button", image: "button", number: "spinbutton", radio: "radio",
  range: "slider", reset: "button", search: "searchbox", submit: "button",
};
const NAMED_BY_CONTENT = new Set(
  "button cell checkbox columnheader heading link menuitem menuitemcheckbox menuitemradio option radio switch tab tooltip treeitem".split(" "),
);
const VALUED = new Set(["combobox", "searchbox", "slider", "spinbutton", "textbox"]);
const TAKES_NO_TEXT = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);
const UNREAD = new Set(["script", "style", "template", "noscript"]);
const CORE = "__findsyoujobsQaCore";

class Refusal extends Error {}

function refuse(why) {
  throw new Refusal(why);
}

function roleOf(el) {
  const given = el.getAttribute("role");
  if (given) {
    return given.trim().split(/\s+/)[0];
  }
  if (el.localName === "input") {
    return el.type === "hidden" ? null : (INPUT_ROLES[el.type] ?? "textbox");
  }
  if (el.localName === "a" && !el.hasAttribute("href")) {
    return null;
  }
  return /^h[1-6]$/.test(el.localName) ? "heading" : (TAG_ROLES[el.localName] ?? null);
}

function seen(el) {
  if (UNREAD.has(el.localName) || el.getAttribute("aria-hidden") === "true") {
    return false;
  }
  if (getComputedStyle(el).display === "contents") {
    return seen(el.parentElement);
  }
  const drawnByItsLabel = el.localName === "input" && el.type === "file";
  return el.localName === "option" || el.checkVisibility({ checkOpacity: !drawnByItsLabel, checkVisibilityCSS: true });
}

function squeezed(text) {
  return text.replace(/\s+/g, " ").trim();
}

function textOf(node, skipControls) {
  if (node.nodeType === Node.TEXT_NODE) {
    return node.data;
  }
  if (node.nodeType !== Node.ELEMENT_NODE || !seen(node)) {
    return "";
  }
  if (skipControls && ["button", "input", "select", "summary", "textarea"].includes(node.localName)) {
    return "";
  }
  if (node.localName === "img") {
    return node.alt;
  }
  const inner = [...node.childNodes].map((child) => textOf(child, skipControls)).join("");
  return getComputedStyle(node).display.startsWith("inline") ? inner : ` ${inner} `;
}

function nameOf(el, role) {
  const ids = el.getAttribute("aria-labelledby");
  if (ids) {
    return squeezed(ids.split(/\s+/).map((id) => textOf(document.getElementById(id) ?? document.createTextNode(""), false)).join(" "));
  }
  const label = el.getAttribute("aria-label");
  if (label && label.trim()) {
    return squeezed(label);
  }
  if (el.labels && el.labels.length > 0) {
    return squeezed([...el.labels].map((each) => textOf(each, true)).join(" "));
  }
  if (el.localName === "img") {
    return squeezed(el.alt);
  }
  if (NAMED_BY_CONTENT.has(role)) {
    return squeezed(textOf(el, false));
  }
  return squeezed(el.getAttribute("title") ?? el.getAttribute("placeholder") ?? "");
}

function isOff(el) {
  return el.matches(":disabled") || el.getAttribute("aria-disabled") === "true";
}

function valueOf(el) {
  if (el.localName === "select") {
    return squeezed(el.selectedOptions[0]?.label ?? "");
  }
  return "value" in el ? String(el.value) : squeezed(el.textContent);
}

function statesOf(el, role) {
  const states = [];
  const says = (attribute) => el.getAttribute(attribute);
  if (role === "heading") {
    states.push(`level=${says("aria-level") ?? el.localName.slice(1)}`);
  }
  if (VALUED.has(role) && valueOf(el) !== "") {
    states.push(`value=${JSON.stringify(valueOf(el))}`);
  }
  if (isOff(el)) {
    states.push("disabled");
  }
  if (el.checked === true || says("aria-checked") === "true") {
    states.push("checked");
  }
  if (el.selected === true || says("aria-selected") === "true") {
    states.push("selected");
  }
  if (says("aria-pressed") === "true") {
    states.push("pressed");
  }
  const isOpen = el.localName === "summary" ? String(el.parentElement.open) : says("aria-expanded");
  if (isOpen) {
    states.push(isOpen === "true" ? "expanded" : "collapsed");
  }
  if (says("aria-current") && says("aria-current") !== "false") {
    states.push(`current=${says("aria-current")}`);
  }
  if (says("aria-busy") === "true") {
    states.push("busy");
  }
  if (says("aria-invalid") === "true") {
    states.push("invalid");
  }
  return states.length > 0 ? ` [${states.join("] [")}]` : "";
}

function holdsARole(el) {
  return [...el.querySelectorAll("*")].some((inner) => roleOf(inner) !== null && seen(inner));
}

function lines(node, depth, out) {
  const pad = "  ".repeat(depth);
  if (node.nodeType === Node.TEXT_NODE) {
    if (squeezed(node.data) !== "") {
      out.push(`${pad}- text ${JSON.stringify(squeezed(node.data))}`);
    }
    return;
  }
  if (node.nodeType !== Node.ELEMENT_NODE || !seen(node)) {
    return;
  }
  const role = roleOf(node);
  if (role === null && !holdsARole(node)) {
    const text = squeezed(textOf(node, false));
    if (text !== "") {
      out.push(`${pad}- text ${JSON.stringify(text)}`);
    }
    return;
  }
  if (role !== null) {
    const name = nameOf(node, role);
    out.push(`${pad}- ${role}${name === "" ? "" : ` ${JSON.stringify(name)}`}${statesOf(node, role)}`);
    if (NAMED_BY_CONTENT.has(role)) {
      return;
    }
  }
  for (const child of node.childNodes) {
    lines(child, role === null ? depth : depth + 1, out);
  }
}

function snapshot() {
  const out = [];
  lines(document.body, 0, out);
  return out.map((line) => `${line}\n`).join("");
}

function find(role, name, takesFirst = false) {
  const matches = [...document.body.querySelectorAll("*")].filter((el) => roleOf(el) === role && seen(el) && nameOf(el, role) === name);
  if (matches.length === 0) {
    refuse(`no element is a ${role} named ${JSON.stringify(name)}. The page has:\n${snapshot()}`);
  }
  if (matches.length > 1 && !takesFirst) {
    refuse(`${matches.length} elements are a ${role} named ${JSON.stringify(name)}, so the name picks no single one`);
  }
  return matches[0];
}

function shown(el) {
  const id = el.id ? `#${el.id}` : "";
  const classes = typeof el.className === "string" && el.className.trim() ? `.${el.className.trim().split(/\s+/).join(".")}` : "";
  return `<${el.localName}${id}${classes}>`;
}

function called(args) {
  return `the ${args.role} ${JSON.stringify(args.name)}`;
}

/** The boxes around `el` that a script can scroll and a user can't, each with its offsets. */
function locked(el) {
  const page = document.documentElement;
  const found = [];
  for (let box = el.parentElement; box !== null; box = box.parentElement) {
    const styles = [box, ...(box === page ? [document.body] : [])].map((each) => getComputedStyle(each));
    const [x, y] = ["overflowX", "overflowY"].map((axis) => styles.some((style) => style[axis] === "hidden"));
    if (x || y) {
      found.push({ box, left: x ? box.scrollLeft : null, top: y ? box.scrollTop : null });
    }
  }
  return found;
}

function putBack({ box, left, top }) {
  const moved = (left !== null && box.scrollLeft !== left) || (top !== null && box.scrollTop !== top);
  box.scrollTo({ left: left ?? box.scrollLeft, top: top ?? box.scrollTop, behavior: "instant" });
  return moved;
}

/** Brings a control under the mouse the way a user can, or refuses. */
function reach(args) {
  const el = find(args.role, args.name, args.first);
  if (isOff(el)) {
    refuse(`${called(args)} is disabled`);
  }
  const boxes = locked(el);
  el.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
  const forced = boxes.map(putBack).includes(true);
  const box = el.getBoundingClientRect();
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const hit = document.elementFromPoint(x, y);
  if (hit === null || !el.contains(hit)) {
    const why = hit === null ? `lies outside the window, at ${Math.round(x)}, ${Math.round(y)}` : `is covered by ${shown(hit)}`;
    refuse(`${called(args)} ${forced ? "lies where no user can scroll to" : why}`);
  }
  return { el, hit, x, y };
}

function click(args) {
  const { el, hit, x, y } = reach(args);
  const at = { bubbles: true, cancelable: true, composed: true, view: window, clientX: x, clientY: y, button: 0 };
  const pointer = { ...at, pointerId: 1, pointerType: "mouse", isPrimary: true };
  hit.dispatchEvent(new PointerEvent("pointerdown", { ...pointer, buttons: 1 }));
  hit.dispatchEvent(new MouseEvent("mousedown", { ...at, buttons: 1, detail: 1 }));
  el.focus();
  hit.dispatchEvent(new PointerEvent("pointerup", pointer));
  hit.dispatchEvent(new MouseEvent("mouseup", { ...at, detail: 1 }));
  hit.dispatchEvent(new MouseEvent("click", { ...at, detail: 1 }));
  return el;
}

function takesText(el) {
  if (el.localName === "textarea" || (el.localName === "input" && !TAKES_NO_TEXT.has(el.type))) {
    return !el.readOnly;
  }
  return el.isContentEditable;
}

function fill(args) {
  if (!takesText(find(args.role, args.name))) {
    refuse(`${called(args)} takes no text`);
  }
  const el = click(args);
  if (el.isContentEditable) {
    getSelection().selectAllChildren(el);
  } else {
    el.select();
  }
  document.execCommand(args.value === "" ? "delete" : "insertText", false, args.value);
  if (valueOf(el) !== args.value) {
    refuse(`${called(args)} holds ${JSON.stringify(valueOf(el))} after the fill, and the fill typed ${JSON.stringify(args.value)}`);
  }
}

function select(args) {
  if (find(args.role, args.name).localName !== "select") {
    refuse(`${called(args)} is no select element. Click it, then click the option`);
  }
  const { el } = reach(args);
  const options = [...el.options];
  const wanted = options.filter((option) => squeezed(option.label) === args.option && !option.disabled);
  if (wanted.length !== 1) {
    refuse(`${called(args)} has no option ${JSON.stringify(args.option)}. It has ${options.map((option) => JSON.stringify(squeezed(option.label))).join(", ")}`);
  }
  el.focus();
  wanted[0].selected = true;
  el.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

/** Hands a file to a file picker, as the system's own dialog does. The dialog itself is outside the page. */
function upload(args) {
  if (find(args.role, args.name).type !== "file") {
    refuse(`${called(args)} picks no file`);
  }
  const { el } = reach(args);
  const picked = new DataTransfer();
  picked.items.add(new File([Uint8Array.from(atob(args.bytes), (letter) => letter.charCodeAt(0))], args.filename));
  el.files = picked.files;
  el.dispatchEvent(new Event("input", { bubbles: true, composed: true }));
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

function press(args) {
  const target = document.activeElement ?? document.body;
  for (const type of ["keydown", "keyup"]) {
    target.dispatchEvent(new KeyboardEvent(type, { key: args.key, bubbles: true, cancelable: true, composed: true, view: window }));
  }
}

function state() {
  const page = document.documentElement;
  const root = document.getElementById("root");
  const alert = [...document.querySelectorAll('[role="alert"]')].find(seen);
  return {
    state: {
      visibility: document.visibilityState,
      mounted: root !== null && root.childElementCount > 0,
      busy: document.querySelector('[aria-busy="true"]') !== null,
      alert: alert === undefined ? null : squeezed(textOf(alert, false)),
      moving: document.getAnimations().filter((each) => each.playState === "running" && Number.isFinite(each.effect.getComputedTiming().endTime)).length,
      title: document.title,
      url: location.href,
      width: innerWidth,
      height: innerHeight,
      language: page.lang,
      direction: page.dir,
      theme: page.dataset.theme ?? null,
    },
  };
}

/** The first call with an `id` starts the action, and a later one with the same `id` tells its answer. */
function core({ id, name, input }) {
  window[CORE] ??= {};
  const calls = window[CORE];
  if (calls[id] === undefined) {
    calls[id] = { pending: true };
    window.__TAURI_INTERNALS__.invoke("dispatch", { name, input }).then(
      (value) => {
        calls[id] = { value };
      },
      (error) => {
        calls[id] = { error: JSON.stringify(error) };
      },
    );
  }
  return { core: calls[id] };
}

function run(verb, args) {
  const verbs = { click, core, fill, press, select, snapshot: () => undefined, state, upload };
  if (!Object.hasOwn(verbs, verb)) {
    return { ok: false, error: `the driver has no verb ${JSON.stringify(verb)}` };
  }
  try {
    const said = verbs[verb](args);
    return { ok: true, ...(said instanceof Element ? {} : said), snapshot: snapshot() };
  } catch (error) {
    return { ok: false, error: error instanceof Refusal ? error.message : String(error.stack ?? error) };
  }
}
