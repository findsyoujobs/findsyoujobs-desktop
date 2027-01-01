(() => {
  const SELECTABLE = new Set(["checkbox", "radio"]);
  const UNTYPED = new Set(["button", "checkbox", "color", "file", "hidden", "image", "radio", "range", "reset", "submit"]);
  const PICKED = new Set(["date", "datetime-local", "month", "time", "week"]);
  const OFFERED = 50;
  const PRESS = ["pointerdown", "mousedown", "pointerup", "mouseup", "click"];
  const KEYS = ["keydown", "keypress", "textInput", "beforeinput", "keyup"];

  const everyRoot = (root) =>
    [...root.querySelectorAll("*")].reduce(
      (roots, host) => (host.shadowRoot ? [...roots, ...everyRoot(host.shadowRoot)] : roots),
      [root],
    );

  const find = (selector) => everyRoot(document).flatMap((root) => [...root.querySelectorAll(selector)]);

  const describe = (node) => {
    if (!node) return "nothing";
    const id = node.id ? `#${node.id}` : "";
    const classes = typeof node.className === "string" ? node.className.split(/\s+/).filter(Boolean) : [];
    return [node.localName + id, ...classes].join(".");
  };

  const kind = (node) => (node.localName === "input" ? `input ${node.type}` : node.localName);

  const disabled = (node) => node.matches(":disabled") || node.getAttribute("aria-disabled") === "true";

  const observed = (node, enough) =>
    new Promise((seen) => {
      const watch = new IntersectionObserver((entries) => {
        if (!enough(entries)) return;
        watch.disconnect();
        seen();
      });
      watch.observe(node);
    });

  const nextFrame = () => observed(document.documentElement, () => true);

  const labelsOf = (node) => [...(node.labels ?? [])];

  const drawn = (node) => {
    const box = node.getBoundingClientRect();
    return box.width > 1 && box.height > 1 && getComputedStyle(node).visibility === "visible";
  };

  const topmost = (node, x, y) => node.getRootNode().elementFromPoint(x, y);

  const activates = (hit, node) => {
    if (!hit) return false;
    if (node.contains(hit)) return true;
    const label = hit.closest("label");
    const other = hit.closest("a, button, input, select, textarea");
    return label?.control === node && !(other && label.contains(other));
  };

  const middle = (node) => {
    const box = [...node.getClientRects()].find(({ width, height }) => width > 1 && height > 1) ?? node.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2 };
  };

  const inView = (node) => {
    const inOtherSite = window !== window.top && window.frameElement === null;
    return observed(node, (entries) => !inOtherSite || entries.some((entry) => entry.isIntersecting));
  };

  const valueOf = (node) => (node.isContentEditable ? node.innerText : node.value);

  const judge = (node) => {
    const described = (node.getAttribute("aria-errormessage") ?? node.getAttribute("aria-describedby") ?? "")
      .split(/\s+/)
      .map((id) => (id ? (node.getRootNode().getElementById(id)?.textContent ?? "") : ""))
      .join(" ")
      .trim();
    const invalid = node.getAttribute("aria-invalid") === "true" || node.validity?.valid === false;
    return invalid ? { invalid: described || node.validationMessage || "" } : {};
  };

  const picked = (node) => node.localName === "input" && PICKED.has(node.type);

  const fitting = (node, text) => {
    const field = node.cloneNode();
    field.value = text;
    if (text === "" || field.value !== text) return { format: node.type };
    return field.validity.valid ? { picked: true } : { outside: field.validationMessage };
  };

  const accepts = (accept, { ending, type }) => {
    const wanted = accept
      .toLowerCase()
      .split(",")
      .map((item) => item.trim())
      .filter((item) => item.startsWith(".") || item.includes("/"));
    const fits = (item) => item === ending || item === type || (item.endsWith("/*") && type.startsWith(item.slice(0, -1)));
    return wanted.length === 0 || wanted.some(fits);
  };

  const listed = (files) => [...files].map(({ name, size }) => ({ name, size }));

  const receive = (node, event, read) => {
    globalThis.awaited = new Promise((begin) => {
      globalThis.awaitReceipt = () => {
        begin(true);
        return receipt;
      };
    });
    const receipt = new Promise((done) => {
      const heard = (happened) => done({ trusted: happened.isTrusted, ...read(happened) });
      node.addEventListener(event, heard, { capture: true, once: true });
      globalThis.giveUp = () => {
        node.removeEventListener(event, heard, { capture: true });
        done(null);
      };
    });
  };

  const aim = async (node) => {
    if (kind(node) === "select") return { wrong: "select" };
    if (disabled(node)) return { disabled: true };
    const target = [node, ...labelsOf(node)].find(drawn);
    if (!target) return { hidden: true };
    target.scrollIntoView({ block: "center", inline: "center", behavior: "instant" });
    await inView(target);
    if (!drawn(target)) return { hidden: true };
    const parts = target === node ? [] : [...target.querySelectorAll("*")].filter(drawn);
    const spots = [target, ...parts].map(middle);
    const over = ({ x, y }) => topmost(target, x, y);
    return spots.find((spot) => activates(over(spot), node)) ?? { blocked: describe(over(spots[0])) };
  };

  const isInUse = (node) => node.getRootNode().activeElement === node;

  const givesOnly = (node, find) => {
    const found = find();
    return found.length === 1 && found[0][0] === node;
  };

  const holdBack = (names, node, find, mayGo) => {
    const act = { over: new AbortController(), mayGo: givesOnly(node, find) };
    const look = (event) => {
      const isStillOn = act.mayGo;
      act.mayGo = false;
      try {
        act.mayGo = isStillOn && mayGo(event) && givesOnly(node, find);
      } finally {
        if (!act.mayGo) {
          event.preventDefault();
          event.stopImmediatePropagation();
        }
      }
    };
    for (const name of names) addEventListener(name, look, { capture: true, signal: act.over.signal });
    return act;
  };

  const until = (read) =>
    new Promise((done) => {
      globalThis.watch?.disconnect();
      const look = () => {
        for (const root of everyRoot(document)) {
          watch.observe(root, { attributes: true, characterData: true, childList: true, subtree: true });
        }
        const seen = read() ?? null;
        if (seen !== null) {
          watch.disconnect();
          done(seen);
        }
      };
      const watch = new MutationObserver(look);
      globalThis.watch = watch;
      look();
    });

  return {
    everyRoot,

    labelsOf,

    drawn,

    valueOf,

    judge,

    find,

    until,

    appears: (selector) => until(() => find(selector).length > 0 || null),

    text: (node) => node.innerText ?? node.textContent,

    value: (node) => valueOf(node) ?? null,

    aim,

    aimToReceive: async (node, event) => {
      const aimed = await aim(node);
      if ("x" in aimed) receive(node, event, (happened) => ({ files: listed(happened.dataTransfer?.files ?? []) }));
      return aimed;
    },

    through: (frame, x, y) => {
      const box = frame.getBoundingClientRect();
      const style = getComputedStyle(frame);
      const at = {
        x: x + box.left + frame.clientLeft + parseFloat(style.paddingLeft),
        y: y + box.top + frame.clientTop + parseFloat(style.paddingTop),
      };
      const hit = topmost(frame, at.x, at.y);
      return hit === frame ? at : { blocked: describe(hit) };
    },

    watchPress: (node, find) => {
      const press = holdBack(PRESS, node, find, (event) => event.composedPath().includes(node));
      const { giveUp } = globalThis;
      globalThis.giveUp = () => {
        press.over.abort();
        giveUp();
      };
      return press.mayGo;
    },

    watchKeys: (node, find) => {
      const hasKeyboard = (event) => event.composedPath()[0] === node && isInUse(node);
      globalThis.keys = holdBack(KEYS, node, find, hasKeyboard);
    },

    mayType: (node) => globalThis.keys.mayGo && isInUse(node),

    endKeys: () => globalThis.keys.over.abort(),

    receipt: () => globalThis.awaitReceipt(),

    awaited: () => globalThis.awaited,

    giveUp: () => globalThis.giveUp(),

    pressed: (node) => ({
      checked: node.checked ?? (node.hasAttribute("aria-checked") ? node.getAttribute("aria-checked") === "true" : null),
      expanded: node.hasAttribute("aria-expanded") ? node.getAttribute("aria-expanded") === "true" : null,
    }),

    toggle: (node) => {
      const role = node.getAttribute("role");
      const own = node.localName === "input" && SELECTABLE.has(node.type);
      if (!own && !["checkbox", "radio", "switch"].includes(role)) {
        return { wrong: kind(node) };
      }
      return { checked: own ? node.checked : node.getAttribute("aria-checked") === "true" };
    },

    startTyping: (node, breaks, text) => {
      const typed = node.isContentEditable || node.localName === "textarea";
      if (!typed && (node.localName !== "input" || UNTYPED.has(node.type))) {
        return { wrong: kind(node) };
      }
      if (disabled(node) || node.readOnly) return { disabled: true };
      if (breaks && !typed) return { breaks: true };
      return picked(node) ? fitting(node, text) : {};
    },

    selectAll: (node) => {
      if (node.isContentEditable) {
        getSelection().selectAllChildren(node);
        return { filled: node.innerText !== "" };
      }
      node.select();
      return { filled: node.value !== "" };
    },

    hold: (node, text) => {
      node.value = text;
    },

    leave: (node) => node.blur(),

    typed: async (node) => {
      await nextFrame();
      return { value: valueOf(node), ...judge(node) };
    },

    choose: (node, label) => {
      if (node.localName !== "select" || node.multiple || node.size > 1) {
        return { wrong: kind(node) };
      }
      if (disabled(node)) return { disabled: true };
      const options = [...node.options];
      const open = options.filter((option) => !option.matches(":disabled"));
      const at = options.findIndex((option) => open.includes(option) && option.label.trim() === label);
      if (at < 0 || label === "") return { offered: open.slice(0, OFFERED).map((option) => option.label.trim()) };
      if (at === node.selectedIndex) return { chosen: true };
      node.selectedIndex = options.length === 1 ? -1 : (at || options.length) - 1;
      return { at };
    },

    chosen: async (node) => {
      await nextFrame();
      return { at: node.selectedIndex, value: node.selectedOptions[0]?.label.trim() ?? "", ...judge(node) };
    },

    startUpload: (node, files) => {
      if (kind(node) !== "input file") return { wrong: kind(node) };
      if (disabled(node)) return { disabled: true };
      if (files.length > 1 && !node.multiple) return { wrong: "a file input that takes 1" };
      if (!files.every((file) => accepts(node.accept, file))) return { accept: node.accept };
      receive(node, "change", () => ({ files: listed(node.files) }));
      return {};
    },

    uploaded: (node) => listed(node.files),

    printable: async () => {
      document.documentElement.getBoundingClientRect();
      const images = [...document.images].map((image) => image.decode().then(() => null, () => image.src.slice(0, 200)));
      await document.fonts.ready;
      return (await Promise.all(images)).filter((broken) => broken !== null);
    },
  };
})()
