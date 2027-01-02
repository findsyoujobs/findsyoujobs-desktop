((verbs) => {
  const { drawn, everyRoot, find, judge, valueOf } = verbs;
  const CONTROL =
    "input, textarea, select, button[aria-haspopup=listbox], [contenteditable=true], [role=radio], [role=checkbox], [role=switch], [role=combobox]:not(input)";
  const OUTSIDE = "header, nav, footer, [role=banner], [role=navigation], [role=search], [role=contentinfo]";
  const NAMES_ITS_BOX = "legend, caption";
  const TITLE = "h1, h2, h3, h4, h5, h6, [role=heading]";
  const HEADING = `${NAMES_ITS_BOX}, ${TITLE}, .education--header, .employment-form > .header-row`;
  const WITH_NO_RANK = 7;
  const CLOSES = "section, article, fieldset, table, [role=group], [role=region]";
  const WHOLE = "form, main, body, [role=main], [role=dialog], [role=form]";
  const RESULTS = "[class*=dropdown-results], [class*=autocomplete-results]";
  const UNREAD = `input, textarea, select, button, option, script, style, svg, noscript, [role=listbox], [role=option], [role=menu], [aria-live], [class*=dropdown-container], ${RESULTS}`;
  const ERROR = "[role=alert], [class*=error i], [class*=failure i], [data-automation-id=errorMessage]";
  const stale = (globalThis.stale ??= new WeakMap());
  const GROUPS = new Set(["radio", "checkboxes", "buttons"]);
  const BUTTONS = new Set(["button", "image", "reset", "submit", "hidden"]);
  const MARK = /[*✱＊]/g;
  const OPTIONAL = /\(\s*optional\s*\)|\boptional\b/i;
  const SPOKEN_MARK = /^\W*required\W*$/i;
  const TRAP =
    /(^|[^a-z])hp_|honey-?pot|beecatcher|hpcsaf|leave-blank|resumator-resumetext-value|resumator-xml-value|for robots only|leave (this|it) (field )?(blank|empty)/i;
  const NO_LABEL =
    /^(attach|attach file|attach resume\/cv|upload|upload file|upload a file|choose file|choose a file|select files?|browse|drop files? here|start typing\.*|type here\.*|select\.*|select one|select an option|search|pick date\.*|enter manually)$/i;
  const NOT_CHOSEN = /^(select|choose|please select|pick|start typing|--|-)( one| an? \w+)?\W*$/i;
  const CHOSEN = /(^|[\s_-])(active|selected|checked|chosen)([\s_-]|$)/i;
  const BUSY = /^(analyzing|uploading|parsing|processing|loading|saving|submitting|please wait)\b.{0,40}$/i;
  const CONSENT = /\b(agree|accept|consent|acknowledge|certify|confirm|authori[sz]e|attest|declare|have read|understand that|terms|privacy)\b/i;
  const REFUSAL = /^no\b|\b(not|don.t|decline to) (agree|accept|consent|acknowledge|confirm|authori[sz]e)\b/i;
  const NOTHING_FOUND = /\bno (options|results|matches|locations?|items)\b|nothing found|(type|start typing) to search/i;

  const labelsOf = (node) => verbs.labelsOf(node).filter((label, _, all) => !all.some((other) => other !== label && label.contains(other)));

  const clean = (text) => (text ?? "").replace(/\s+/g, " ").trim();

  const seen = (node) => {
    if (!drawn(node)) return false;
    const box = node.getBoundingClientRect();
    if (box.right + scrollX <= 0 || box.bottom + scrollY <= 0) return false;
    for (let at = node; at; at = at.parentElement ?? at.getRootNode().host) {
      if (getComputedStyle(at).opacity === "0") return false;
    }
    return true;
  };

  const words = (node, before) => {
    const parts = [];
    const walk = (at) => {
      if (at === before) return false;
      if (at.nodeType === Node.TEXT_NODE) {
        parts.push(at.data);
        return true;
      }
      if (at.nodeType !== Node.ELEMENT_NODE && at.nodeType !== Node.DOCUMENT_FRAGMENT_NODE) return true;
      if (at !== node && at.nodeType === Node.ELEMENT_NODE && at.matches(UNREAD)) return !(before && at.contains(before));
      if (at.nodeType === Node.ELEMENT_NODE && getComputedStyle(at).display === "none") return !(before && at.contains(before));
      if (at !== node && SPOKEN_MARK.test(at.textContent) && !seen(at)) {
        parts.push("(required)");
        return !(before && at.contains(before));
      }
      return [...at.childNodes].every(walk);
    };
    walk(node);
    return clean(parts.join(" "));
  };

  const byId = (node, name) =>
    (node.getAttribute(name) ?? "")
      .split(/\s+/)
      .map((id) => (id ? node.getRootNode().getElementById(id) : null))
      .filter(Boolean);

  const unmarked = (text) => clean(text.replace(MARK, "").replace(/\(\s*(required|optional)\s*\)/gi, ""));

  const nameOf = (text) => unmarked(text).replace(/\s*:$/, "");

  const readable = (text) => (text && !NO_LABEL.test(clean(text.replace(MARK, ""))) ? text : "");

  const isTrap = (node, label) =>
    [node.name, node.id, node.getAttribute("data-automation-id"), node.className, label].some(
      (text) => typeof text === "string" && TRAP.test(text),
    );

  const holdsNative = (node) => node.matches("[role=radio], [role=checkbox]") && [...node.querySelectorAll("input[type=radio], input[type=checkbox]")].some(isSeen);

  const isControl = (node) => !(node.localName === "input" && BUTTONS.has(node.type)) && !node.closest("[role=listbox]") && !holdsNative(node);

  const isDummy = (node) => node.getAttribute("aria-hidden") === "true" && node.tabIndex < 0;

  const isSeen = (node) =>
    node.type === "file" || (seen(node) && !isDummy(node)) || (/^(radio|checkbox)$/.test(node.type) && labelsOf(node).some(seen));

  const parentOf = (node) => node.parentElement ?? node.getRootNode().host ?? null;

  const isMenu = (node) => node.getAttribute("role") === "combobox" && drawn(node) && seen(parentOf(node));

  const controlsIn = (node) => [...node.querySelectorAll(CONTROL)].filter((one) => isControl(one) && (isSeen(one) || isMenu(one)));

  const questionOf = (group) => {
    let question = group[0];
    for (let up = parentOf(question); up && !up.matches(WHOLE); up = parentOf(up)) {
      if (controlsIn(up).some((other) => !group.includes(other))) break;
      question = up;
    }
    return question;
  };

  const isRequired = (node) => node.required || node.getAttribute("aria-required") === "true";

  const isMarked = (group, label, from) =>
    group.some(isRequired) ||
    /[*✱＊]|\(\s*required\s*\)/i.test(label) ||
    [...from, ...from.flatMap((node) => [...node.querySelectorAll("*")])].some(
      (node) => typeof node.className === "string" && /(^|[\s_-])required/i.test(node.className),
    );

  const isBefore = (one, node) => Boolean(one.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING) && !one.contains(node);

  const rankOf = (heading) => Number(heading.getAttribute("aria-level") ?? /^h(\d)$/.exec(heading.localName)?.[1] ?? WITH_NO_RANK);

  const isHigher = (rank, ranks) => rank < Math.min(...ranks) || (rank === WITH_NO_RANK && !ranks.includes(rank));

  const headingsOver = (node, over = []) => {
    const isClosed = (box) => box !== null && !box.contains(node) && box.querySelector(CONTROL) !== null;
    const isOver = (heading, up) =>
      over.length === 0 ||
      (heading.parentElement === up && heading.matches(NAMES_ITS_BOX)) ||
      (isHigher(rankOf(heading), over.map(rankOf)) && !isClosed(heading.closest(CLOSES)));
    for (let up = parentOf(node); up; up = parentOf(up)) {
      const above = [...up.children].filter((child) => isBefore(child, node));
      for (const child of above.reverse()) {
        const hasItsOwn = over.length === 0 && controlsIn(child).length > 0;
        const headings = child.matches(HEADING) ? [child] : [...child.querySelectorAll(HEADING)];
        if (!hasItsOwn) for (const heading of headings.reverse()) if (words(heading) && isOver(heading, up)) over.push(heading);
      }
      if (up.matches("body")) break;
    }
    return over;
  };

  const headingsOf = (node, question) => {
    const inside = [...question.querySelectorAll(TITLE)].filter((heading) => isBefore(heading, node));
    return headingsOver(question, inside.slice(-1));
  };

  const groupsOver = (node) => {
    const names = [];
    for (let up = parentOf(node); up; up = parentOf(up)) if (up.matches("[role=group], [role=region]")) names.push(clean(up.getAttribute("aria-label")));
    return names;
  };

  const questionText = (group) => {
    const [first] = group;
    const stop = questionOf(group);
    const own = group.flatMap(labelsOf);
    for (let up = parentOf(first); up; up = parentOf(up)) {
      const outer = own.find((label) => up.contains(label)) ?? first;
      const before = outer.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING ? outer : first;
      const text = readable(words(up, before));
      if (text) return { text, from: [up] };
      if (up === stop || up.matches(WHOLE)) break;
    }
    return { text: "", from: [] };
  };

  const labelOf = (node, isGroup) => {
    if (isGroup) {
      const box = node[0].closest("fieldset, [role=radiogroup], [role=group]");
      if (box && node.every((one) => box.contains(one))) {
        const legend = box.querySelector(":scope > legend");
        const named = legend ? [legend] : byId(box, "aria-labelledby");
        const text = readable(clean(named.map((one) => words(one)).join(" ")) || clean(box.getAttribute("aria-label")));
        if (text) return { text, from: named };
      }
      return questionText(node);
    }
    const own = labelsOf(node);
    const text = readable(clean(own.map((label) => words(label)).join(" ")));
    const asked = text && node.type === "checkbox" ? questionText([node]) : { text: "", from: [] };
    if (text) return { text: clean(`${asked.text} ${text}`), from: [...own, ...asked.from] };
    const named = byId(node, "aria-labelledby");
    const other = readable(clean(named.map((one) => words(one)).join(" ")));
    if (other) return { text: other, from: named };
    const said = clean(node.getAttribute("aria-label"));
    if (said && node.localName !== "button" && said !== clean(node.placeholder) && readable(said)) return { text: said, from: [] };
    const around = questionText([node]);
    if (around.text) return around;
    return { text: readable(clean(node.placeholder)) || clean(node.getAttribute("title")), from: [] };
  };

  const chosenIn = (question) => {
    const picked = [...question.querySelectorAll("*")].filter(
      (node) =>
        typeof node.className === "string" &&
        /(single-?value|multi-?value__label|multiValueLabel)/i.test(node.className) &&
        seen(node),
    );
    const items = [...question.querySelectorAll("[data-automation-id=selectedItem]")].filter(seen);
    return [...picked, ...items].map((node) => clean(node.innerText)).filter(Boolean);
  };

  const isError = (node) => seen(node) && node.querySelector(CONTROL) === null && clean(node.innerText) !== "";

  const sayingWhy = (node) => byId(node, "aria-errormessage")[0] ?? node;

  const wrongNodes = () => [...find(ERROR).filter(isError), ...find("[aria-invalid=true]").map(sayingWhy)];

  const isNew = (node) => stale.get(node) !== clean(node.innerText);

  const complaints = () =>
    find(ERROR)
      .filter(isError)
      .flatMap((box) => [...box.querySelectorAll("*")].filter((node) => node.childElementCount === 0).map((node) => ({ words: clean(node.innerText), is_new: isNew(box) })));

  const errorOf = (group, question, label) => {
    const [node] = group;
    const { invalid } = judge(node);
    const drawnError = [...question.querySelectorAll(ERROR)].find(isError);
    if (drawnError) return { words: clean(drawnError.innerText), is_new: isNew(drawnError) };
    if (node.getAttribute("aria-invalid") === "true") return { words: invalid || "invalid", is_new: isNew(sayingWhy(node)) };
    const named = label && complaints().find((one) => one.words.endsWith(`: ${label}`));
    return named || null;
  };

  const isTicked = (group, box) => box.type === "checkbox" && box.name !== "" && group.some((one) => one.checked && one.name === box.name);

  const refusalOf = (group) => {
    const own = group.find((node) => node.form && !node.form.noValidate && node.willValidate && !node.validity.valid && !isTicked(group, node));
    return own ? own.validationMessage || "invalid" : null;
  };

  const JAZZHR_DATE = ".resumator-datepicker";
  const TYPEAHEAD = /location-input|typeahead|autocomplete|pac-target/i;

  const controlOf = (node, question) => {
    const role = node.getAttribute("role");
    if (node.localName === "select") return "select";
    if (node.localName === "textarea" || node.isContentEditable) return "long_text";
    if (node.type === "file") return "file";
    if (node.localName === "button") return "menu";
    if (role === "spinbutton" && node.type !== "number") return "text";
    if (node.dataset.uxiWidgetType === "selectinput") return "prompt";
    const list = /list|both/.test(node.getAttribute("aria-autocomplete") ?? "");
    if (role === "combobox" || list) return "combobox";
    if (role === "switch" || role === "checkbox" || node.type === "checkbox") return "checkbox";
    if (TYPEAHEAD.test(node.className) || question.querySelector(RESULTS)) return "typeahead";
    return "text";
  };

  const isNoAnswer = (option) => option.value === "" || (option.index === 0 && /^\W*no answer\W*$/i.test(option.label));

  const isReactSelect = (input) => input.parentElement?.dataset.value !== undefined;

  const holds = (node, control, question) => {
    if (control === "select") return [...node.selectedOptions].filter((option) => !isNoAnswer(option)).map((option) => clean(option.label)).join("\n");
    if (control === "file") {
      const names = [...node.files].map((file) => file.name);
      const chips = [...question.querySelectorAll("*")].filter((one) => one.childElementCount === 0 && /\.(pdf|docx?|txt)$/i.test(clean(one.textContent)));
      return clean([...names, ...chips.filter(seen).map((chip) => chip.textContent)][0]);
    }
    if (control === "menu") {
      const shown = clean(node.innerText);
      return NOT_CHOSEN.test(shown) ? "" : shown;
    }
    if (control === "prompt") return chosenIn(question).join("\n");
    if (control === "combobox") return chosenIn(question).join("\n") || (isReactSelect(node) ? "" : (node.value ?? ""));
    if (control === "checkbox") return "";
    return valueOf(node) ?? "";
  };

  const optionsOf = (node) =>
    [...node.options].filter((option) => !isNoAnswer(option) && !option.disabled).map((option) => ({ label: clean(option.label), on: option.selected }));

  const isOn = (node) => node.checked ?? node.getAttribute("aria-checked") === "true";

  const said = (node) => clean(labelsOf(node).map((label) => words(label)).join(" ")) || clean(node.getAttribute("aria-label")) || clean(node.innerText) || clean(node.value);

  const areConsents = (boxes) => {
    const must = boxes.filter(isRequired).map(said);
    return must.length > 0 && must.every((label) => CONSENT.test(label) && !REFUSAL.test(label));
  };

  const isYesNo = (group) => group.map((one) => said(one).toLowerCase()).sort().join() === "no,yes";

  const isBox = (node) => node.type === "checkbox" || node.getAttribute("role") === "checkbox";

  const startOf = (box) => labelsOf(box).find((label) => label.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING) ?? box;

  const between = (up, one, next) => clean(words(up, startOf(next)).slice(words(up, startOf(one)).length).replace(said(one), ""));

  const boxesOf = (box) => {
    for (let up = parentOf(box); up && !up.matches(WHOLE); up = parentOf(up)) {
      const all = controlsIn(up);
      if (!all.every(isBox)) return [];
      const { text } = questionText(all);
      if (all.length > 1 && text) return isYesNo(all) || isMarked([], text, []) ? all : [];
    }
    return [];
  };

  const describe = (group, control, choices) => {
    const [node] = group;
    const isGroup = GROUPS.has(control);
    const question = questionOf(group);
    const { text, from } = labelOf(isGroup ? group : node, isGroup);
    const box = !isGroup && node.closest("[role=group], fieldset");
    const name = box && (box.querySelectorAll(CONTROL).length > 1 || node.getAttribute("role") === "spinbutton") && (byId(box, "aria-labelledby")[0] ?? box.querySelector(":scope > legend"));
    const around = name ? readable(words(name)) : "";
    const label = nameOf(text);
    const hidden = [...question.querySelectorAll("input")].filter(isDummy);
    const required = !OPTIONAL.test(text) && (isMarked([...group, ...hidden], text, from) || isMarked([], around, []));
    const aboveOf = (one, at) => {
      if (control !== "checkboxes" || (at > 0 && one.name && one.name === group[at - 1].name)) return null;
      const asked = at > 0 ? readable(between(question, group[at - 1], one)) : questionText(group).text;
      return asked ? { label: nameOf(asked), required: !OPTIONAL.test(asked) && (required || isMarked([], asked, [])) } : null;
    };
    const [section = "", ...over] = headingsOf(node, around && !question.contains(box) ? box : question).map((heading) => words(heading));
    return {
      over: [...over, ...groupsOver(question)].filter(Boolean).reverse(),
      section,
      within: unmarked(around),
      label,
      control,
      kind: node.type ?? "",
      required,
      multiple:
        node.multiple === true ||
        node.getAttribute("aria-multiselectable") === "true" ||
        /\[\]$/.test(node.id) ||
        node.closest("[class*='--is-multi']") !== null ||
        control === "checkboxes",
      value: isGroup ? "" : holds(node, control, question),
      on: !isGroup && control === "checkbox" && isOn(node),
      limit: node.maxLength > 0 ? node.maxLength : null,
      format: clean(node.placeholder) || (node.matches(JAZZHR_DATE) ? "YYYY-MM-DD" : ""),
      signs: /signature/i.test(node.name),
      trap: isTrap(node, text),
      error: errorOf(group, question, label),
      refusal: refusalOf(group),
      about: clean(question.innerText).slice(0, 600),
      choices: choices.map((choice, at) => ({ ...choice, above: aboveOf(group[at], at) })),
    };
  };

  const yesNo = () => {
    const pairs = new Map();
    for (const button of find("button, [role=button]")) {
      if (!seen(button) || !/^(yes|no)$/i.test(clean(button.innerText)) || button.closest("[role=listbox]")) continue;
      const parent = parentOf(button);
      pairs.set(parent, [...(pairs.get(parent) ?? []), button]);
    }
    return [...pairs.values()].filter((pair) => pair.length > 1);
  };

  const COOKIES = "[id*=cookie i], [class*=cookie i], [id*=onetrust i], [aria-label*=cookie i]";
  const CHALLENGE = /recaptcha|hcaptcha|turnstile|challenges\.cloudflare|arkoselabs|funcaptcha/i;

  const fields = () => {
    const found = [];
    if (CHALLENGE.test(location.href)) return found;
    const taken = new Set();
    const add = (group, control, choices) => {
      const read = describe(group, control, choices.map(({ label, on }) => ({ label, on })));
      found.push([group[0], { field: read }]);
      for (const { node } of choices) if (node) found.push([node, {}]);
    };
    const inOrder = (one, other) => (one[0].compareDocumentPosition(other[0]) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1);
    const pairs = yesNo();
    for (const pair of pairs) for (const box of parentOf(pair[0]).querySelectorAll("input")) taken.add(box);
    const nodes = find(CONTROL).filter((node) => isControl(node) && !taken.has(node) && (isSeen(node) || isMenu(node)) && !node.closest(OUTSIDE) && !node.closest(COOKIES));
    const groups = [];
    for (const node of nodes) {
      const role = node.getAttribute("role");
      const isSettled = node.readOnly && role !== "combobox" && !(isRequired(node) && node.value === "");
      if (taken.has(node) || node.disabled || isSettled) continue;
      const isRadio = node.type === "radio" || role === "radio";
      if (!isRadio && !isBox(node)) {
        groups.push([node, "one"]);
        continue;
      }
      const asked = isBox(node) ? boxesOf(node) : [];
      const same = asked.length ? asked : nodes.filter((other) => {
        if (other === node) return true;
        if (taken.has(other) || other.type !== node.type || other.getAttribute("role") !== role || other.getRootNode() !== node.getRootNode()) return false;
        if (node.name && node.name === other.name && node.form === other.form) return true;
        const box = node.closest(isRadio ? "[role=radiogroup], fieldset" : "fieldset, [role=group]");
        return box !== null && box.contains(other);
      });
      for (const other of same) taken.add(other);
      if (isBox(node) && (same.length === 1 || areConsents(same))) groups.push(...same.map((box) => [box, "one"]));
      else groups.push([node, isRadio ? "radio" : "checkboxes", same]);
    }
    for (const pair of pairs) if (!pair[0].closest(OUTSIDE)) groups.push([pair[0], "buttons", pair]);
    for (const [node, control, same] of groups.sort(inOrder)) {
      if (control === "one") {
        const actual = controlOf(node, questionOf([node]));
        add([node], actual, actual === "select" ? optionsOf(node) : []);
      } else {
        const isPressed = (one) => (control === "buttons" ? CHOSEN.test(one.className) || one.getAttribute("aria-pressed") === "true" : isOn(one));
        add(same, control, same.map((one) => ({ node: one, label: said(one), on: isPressed(one) })));
      }
    }
    return found;
  };

  const listOf = (field) => {
    const [named] = [...byId(field, "aria-controls"), ...byId(field, "aria-owns")];
    const inside = named && [...named.querySelectorAll("[role=option]")].filter(seen);
    if (inside?.length) return inside;
    const question = questionOf([field]);
    const others = find("[aria-expanded=true]").filter((other) => other !== field && other.getRootNode() === field.getRootNode() && !question.contains(other));
    const theirs = others.flatMap((other) => [...byId(other, "aria-controls"), ...byId(other, "aria-owns")]);
    const all = find("[role=option]").filter((option) => seen(option) && !theirs.some((list) => list.contains(option)));
    if (all.length) return all;
    const lists = [...question.querySelectorAll("[class*=dropdown], [class*=results], [class*=suggest], [class*=autocomplete], [class*=menu]")].filter(seen);
    const leaves = lists.flatMap((list) => [...list.children]).filter((item) => seen(item) && clean(item.innerText) && !item.contains(field) && !item.querySelector("input"));
    return leaves.filter((leaf) => !leaves.some((other) => other !== leaf && leaf.contains(other)));
  };

  const isBusy = (node) => BUSY.test(clean(node.innerText));

  const options = (field, typed) => {
    globalThis.asked = field;
    const isOption = (node) => !isBusy(node) && !NOTHING_FOUND.test(node.innerText) && !NOT_CHOSEN.test(clean(node.innerText));
    const list = listOf(field).filter(isOption);
    const wanted = clean(typed).toLowerCase().split(/[\s,]+/)[0];
    const fresh = !wanted || list.some((option) => clean(option.innerText).toLowerCase().includes(wanted));
    if (list.length && fresh) return list.map((option) => clean(option.innerText));
    const own = byId(field, "aria-controls");
    if (wanted && own.some((one) => seen(one) && !clean(one.innerText))) return [];
    const open = [...own, questionOf([field]), ...find("[role=listbox]").filter(seen)];
    return open.some((one) => NOTHING_FOUND.test(one.innerText ?? "")) ? [] : null;
  };

  const below = (field, offered) => {
    if (chosenIn(questionOf([field])).length) return [];
    const list = listOf(field).filter((node) => !isBusy(node)).map((option) => clean(option.innerText));
    if (!list.length) return field.dataset.uxiWidgetType === "selectinput" ? null : [];
    return list.every((option) => offered.includes(option)) ? null : list;
  };

  const busy = () => find("*").some((node) => node.childElementCount === 0 && isBusy(node) && seen(node));

  const holdsFile = (name) =>
    find("input[type=file]").some((input) => seen(input) && input.files[0]?.name === name) ||
    (document.body?.innerText ?? "").includes(name) ||
    find("*").some((node) => node.childElementCount === 0 && node.textContent.includes(name) && seen(node));

  const text = () => {
    const isDrawn = document.body && getComputedStyle(document.body).display !== "none";
    return (isDrawn ? document.body.innerText : "").split(/\n+/).map(clean).filter(Boolean);
  };

  const hear = (event) => {
    const node = event.isTrusted && event.composedPath().find((one) => one.matches?.("button, input[type=submit], [role=button], a[href='#']"));
    const text = node && clean(node.innerText || node.value);
    if (text && (node.form || !/^apply/i.test(text))) globalThis.presses.push(text);
  };
  if (!globalThis.presses) addEventListener("click", hear, true);
  globalThis.presses ??= [];

  const buttons = () =>
    find("button, input[type=submit], input[type=button], a, [role=button], [role=tab]")
      .filter((node) => seen(node) && !node.closest("[role=listbox], [role=option]"))
      .map((node) => [
        node,
        {
          text: clean(node.innerText || node.value || node.getAttribute("aria-label")),
          submits: node.type === "submit" && Boolean(node.form),
          link: node.matches("a:not([href='#'])"),
          outside: node.closest(OUTSIDE) !== null,
          off: node.disabled === true || node.getAttribute("aria-disabled") === "true",
          section: headingsOver(node).slice(0, 1).map((heading) => words(heading)).join(""),
          over: (() => {
            for (let up = node; up; up = parentOf(up)) {
              if (/^(fixed|sticky)$/.test(getComputedStyle(up).position) || up.matches("[role=dialog], dialog")) return clean(up.innerText).slice(0, 300);
            }
            return "";
          })(),
        },
      ]);

  const challenge = () =>
    [...document.querySelectorAll("iframe")].some((frame) => {
      const box = frame.getBoundingClientRect();
      const from = frame.src ?? "";
      const isOne = CHALLENGE.test(`${from} ${frame.title}`);
      return isOne && seen(frame) && box.width > 100 && box.height > 60 && !/size=invisible/.test(from) && getComputedStyle(frame).pointerEvents !== "none";
    });

  const page = () => ({
    mark: mark(),
    url: location.href,
    title: document.title,
    lines: text(),
    passwords: find("input[type=password]").filter(seen).length,
    challenge: challenge(),
    fields: fields().length,
    presses: globalThis.presses,
    top: window === window.top,
    ready: isLoaded(),
  });

  const isLoaded = () => document.readyState === "complete";

  const mark = () => {
    const shown = `${location.href}\n${text().join("\n")}\n${wrongNodes().filter(isNew).length}\n${challenge()}\n${isLoaded()}`;
    let hash = 0;
    for (const char of shown) hash = (Math.imul(hash, 31) + char.codePointAt(0)) | 0;
    return `${performance.timeOrigin} ${hash}`;
  };

  return {
    remember: () => {
      for (const node of wrongNodes()) stale.set(node, clean(node.innerText));
      return [];
    },
    fields,
    buttons,
    options,
    below,
    page,
    seen,
    gone: (node) => (seen(node) ? null : true),
    changed: (known) => (known.includes(mark()) ? null : page()),
    listed: () => (globalThis.asked ? listOf(globalThis.asked).map((option) => [option, clean(option.innerText)]) : []),
    still: () => (busy() ? null : true),
    openers: () => find("#resumator-choose-upload").filter(seen).map((node) => [node, null]),
    filed: (name) => (busy() || !holdsFile(name) ? null : true),
    shown: (name) => [[document.body ?? document.documentElement, holdsFile(name)]],
    today: () => {
      const now = new Date();
      return [now.getFullYear(), now.getMonth() + 1, now.getDate()];
    },
  };
})
