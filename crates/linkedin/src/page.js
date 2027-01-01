(verbs) => {
  const INVITE = 'a[href*="/preload/custom-invite/"]';
  const words = (text) => (text ?? "").replace(/\s+/g, " ").trim();
  const shown = (selector) => verbs.find(selector).filter(verbs.drawn);
  const names = (node) => [words(node.innerText), words(node.getAttribute("aria-label"))];
  const reads = (node, wanted) => names(node).some((name) => name.toLowerCase() === wanted.toLowerCase());
  const main = () => document.querySelector("main");

  const handleOf = (link, part) => {
    const [, kind, handle] = new URL(link.href).pathname.split("/");
    return kind === part ? decodeURIComponent(handle ?? "") : "";
  };

  const isOnTop = (node) => {
    node.scrollIntoView({ block: "center", behavior: "instant" });
    const box = node.getBoundingClientRect();
    const hit = node.getRootNode().elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && node.contains(hit);
  };

  const pressable = (within) => shown("button, a, [role=button], [role=menuitem]").filter((node) => !within || within.contains(node));
  const found = (nodes) => nodes.filter(isOnTop).map((node) => [node, null]);
  const dialog = () => shown("[role=dialog], [role=alertdialog], dialog, .artdeco-modal")[0];

  const linked = (part, action) => {
    const seen = new Map();
    for (const link of main()?.querySelectorAll(`a[href*="/${part}/"]`) ?? []) {
      const handle = handleOf(link, part);
      const name = words(link.innerText).split(" • ")[0];
      if (!handle || !name || seen.has(handle)) continue;
      let card = link;
      for (let up = 0; up < 8 && card.parentElement && !action.test(card.innerText); up += 1) card = card.parentElement;
      seen.set(handle, { link, handle, name, card });
    }
    return [...seen.values()];
  };

  const degreeOf = (text) => Number(text.match(/[•·] ?([123])(st|nd|rd)\b/)?.[1] ?? 0) || null;

  const linesOf = ({ card, name }) => {
    const furniture = /^(View |Status is |Connect$|Message$|Follow$|Following$|Pending$|[•·]|[123](st|nd|rd))|mutual connection|degree connection/;
    const lines = card.innerText.split("\n").map(words).filter(Boolean);
    return lines.filter((line) => !line.startsWith(name) && !furniture.test(line));
  };

  const boxes = () => shown(".msg-form__contenteditable, [contenteditable=true][role=textbox]");

  const chatOf = (box) => {
    let chat = box;
    for (let up = 0; up < 25 && chat.parentElement && !/msg-overlay-conversation-bubble|msg-convo-wrapper|msg-thread/.test(chat.className); up += 1) chat = chat.parentElement;
    return chat;
  };

  const talks = () => shown("li[class*=conversation-listitem]").map((item) => [item, words(item.querySelector("[class*=participant-names]")?.innerText)]);

  const ownInvites = () => {
    const person = handleOf(location, "in").toLowerCase();
    return shown(INVITE).filter((link) => new URL(link.href).searchParams.get("vanityName")?.toLowerCase() === person);
  };

  return {
    warnings: () => shown("[role=alert], [role=alertdialog], [role=dialog], dialog, .artdeco-modal").map((node) => [node, words(node.innerText).slice(0, 2000)]),

    me: () => {
      const face = shown("header img[alt], nav img[alt]").find((image) => words(image.alt) && !/logo/i.test(image.alt));
      return face ? { name: words(face.alt).replace(/^Photo of /, "") } : null;
    },

    through: () => (/^\/(login|uas|checkpoint|authwall|signup)/.test(location.pathname) || window !== window.top ? null : true),

    drawn: () => (main() ? true : null),

    results: () => {
      if (main()?.querySelector('a[href*="/in/"], a[href*="/company/"]')) return true;
      return /No (results|conversations|messages)/i.test(words(main()?.innerText)) ? false : null;
    },

    staff: () => {
      const link = main()?.querySelector('a[href*="currentCompany="]');
      return link ? new URL(link.href).searchParams.get("currentCompany") : null;
    },

    ofCompany: () => (new URLSearchParams(location.search).has("currentCompany") ? true : null),

    inbox: () => (talks().length > 0 || /No (conversations|messages)/i.test(words(main()?.innerText)) ? true : null),

    cards: () =>
      linked("in", /\b(Connect|Message|Follow|Pending)\b/).map((one) => {
        const [headline, place] = linesOf(one);
        return [
          one.link,
          {
            person: { handle: one.handle, name: one.name },
            degree: degreeOf(words(one.card.innerText)),
            headline: headline ?? "",
            place: place ?? "",
            is_invited: /\bPending\b/.test(one.card.innerText),
          },
        ];
      }),

    companies: () =>
      linked("company", /\bfollowers\b/).map((one) => {
        const lines = linesOf(one);
        return [one.link, { handle: one.handle, name: one.name, about: lines[0] ?? "" }];
      }),

    profile: () => {
      const name = words(main()?.querySelector("h1")?.innerText);
      if (!name) return null;
      return {
        name,
        degree: degreeOf(words(main().innerText)),
        is_invited: pressable(main()).some((node) => names(node).some((text) => /^Pending\b/.test(text))),
      };
    },

    invite: () => found(ownInvites()).slice(0, 1),

    unknownInvite: (name) => {
      const isTheirs = ([text, label]) => (label === "" ? text === "Connect" : label === `Invite ${name} to connect`);
      const unknown = pressable().filter((node) => isTheirs(names(node)) && !node.matches(INVITE));
      return [...ownInvites(), ...unknown].map((node) => [node, null]);
    },

    more: () => found(pressable(main()).filter((node) => reads(node, "More") || reads(node, "More actions"))).slice(0, 1),

    form: () => {
      const form = dialog();
      if (!form) return null;
      const bare = pressable(form).find((node) => reads(node, "Send without a note"));
      return {
        text: words(form.innerText).slice(0, 2000),
        asks_for_email: verbs.everyRoot(form).some((root) => root.querySelector("input[type=email]")),
        can_send: Boolean(bare) && !bare.matches(":disabled, [aria-disabled=true]"),
        can_note: pressable(form).some((node) => reads(node, "Add a note")),
      };
    },

    noForm: () => (dialog() ? null : true),

    button: (label) => {
      const form = dialog();
      return form ? found(pressable(form).filter((node) => reads(node, label))).slice(0, 1) : [];
    },

    note: () => shown("textarea").slice(0, 1).map((node) => [node, null]),

    noteIs: () => shown("textarea").map((node) => [node, node.value]),

    invited: () => (location.pathname.includes("/invitation-manager/") ? linked("in", /\bWithdraw\b/).map(({ link, handle }) => [link, handle]) : []),

    listed: () => (location.pathname.includes("/invitation-manager/") && /\bSent\b/.test(main()?.innerText ?? "") ? true : null),

    chats: () => found(pressable().filter((node) => names(node).some((name) => /^Close your .*conversation/.test(name)))).slice(0, 1),

    message: () => {
      const isOwn = (link) => main()?.contains(link) && !link.hasAttribute("aria-label") && reads(link, "Message");
      const own = shown('a[href*="/messaging/compose/"]').filter(isOwn);
      return new Set(own.map((link) => link.href)).size === 1 ? found(own).slice(0, 1) : [];
    },

    box: () => {
      const box = boxes().at(-1);
      return box ? { head: words(chatOf(box).innerText).slice(0, 400), text: words(box.innerText) } : null;
    },

    writeIn: () => boxes().slice(-1).map((node) => [node, null]),

    send: () => {
      const box = boxes().at(-1);
      const chat = box && chatOf(box);
      return found(shown("button").filter((node) => chat?.contains(node) && reads(node, "Send"))).slice(0, 1);
    },

    said: () => (shown("[class*=msg-s-event-listitem__body]").length > 0 ? true : null),

    lines: () => {
      let from = "";
      return shown("[class*=msg-s-event-listitem__body]").map((body) => {
        const event = body.closest("[class*=msg-s-message-list__event], li") ?? body;
        from = words(event.querySelector("[class*=message-group__name]")?.innerText) || from;
        return [body, { from, text: words(body.innerText) }];
      });
    },

    talks: () =>
      talks().map(([item, name]) => {
        const last = words(item.querySelector("[class*=message-snippet]")?.innerText);
        return [item, { name, last: last.replace(/^You: /, ""), is_ours: last.startsWith("You:") }];
      }),

    talk: (name) => talks().filter(([, listed]) => listed === name).map(([item]) => [item, null]),

    connected: () => linked("in", /\bMessage\b/).map(({ link, handle }) => [link, handle]),
  };
}
