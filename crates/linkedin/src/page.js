(verbs) => {
  const INVITE = 'a[href*="/preload/custom-invite/"]';
  const CHAT = '[class*="msg-overlay-conversation-bubble"], [class*="msg-convo-wrapper"], [class*="msg-thread"]';
  const SAID = "[class*=msg-s-message-list__event], [class*=msg-s-event], [class*=conversation-listitem]";
  const LIST = "[class*=msg-s-message-list]";
  const DAY = /^(today|yesterday|(mon|tues|wednes|thurs|fri|satur|sun)day|(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec) \d{1,2}(, \d{4})?)$/i;
  const OF_NOBODY = /^(New message|[123](st|nd|rd)|Mobile|Active now|\d+\w+ ago|Write a message(…|\.{3}))$/;
  const PRONOUNS = /^(He\/Him|She\/Her|They\/Them)$/;
  const INVITEE = /Personalize your invitation to (.+?) by adding a note\./g;
  const OF_A_FORM = new RegExp(
    [
      "Dialog content (?:start|end)[.]",
      "Add a note to your invitation[?]?",
      "LinkedIn members are more likely to accept invitations that include a note[.]",
      "[0-9]+ personalized invitations? remaining for this month[.]",
      "Please limit personal note to [0-9]+ characters[.]",
      "[0-9]+/[0-9]+",
      "Add a note",
      "Send without a note",
      "Cancel",
      "Send",
    ].join("|"),
    "g",
  );
  const isPage = window === top;
  const words = (text) => (text ?? "").normalize().replace(/\s+/g, " ").trim();
  const isFilled = (name) => name !== "" && !/[{}]/.test(name);
  const drawn = (selector) => verbs.find(selector).filter(verbs.drawn);
  const shown = (selector) => (isPage ? drawn(selector) : []);
  const names = (node) => [words(node.innerText), words(node.getAttribute("aria-label"))];
  const reads = (node, wanted) => names(node).some((name) => name.toLowerCase() === wanted.toLowerCase());
  const main = () => (isPage ? document.querySelector("main") : null);

  const handleOf = (link, part) => {
    const [, kind, handle] = new URL(link.href).pathname.split("/");
    return kind === part ? decodeURIComponent(handle ?? "") : "";
  };

  const isAt = (handle) => handleOf(location, "in").toLowerCase() === handle.toLowerCase();

  const isOnTop = (node) => {
    node.scrollIntoView({ block: "center", behavior: "instant" });
    const box = node.getBoundingClientRect();
    const hit = node.getRootNode().elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return hit !== null && node.contains(hit);
  };

  const profile = () => {
    const name = words(document.title).match(/^(?:\(\d+\+?\) )?(.+) \| LinkedIn$/)?.[1];
    const heading = [...(main()?.querySelectorAll("h1, h2") ?? [])].find((node) => words(node.innerText) === name);
    const card = heading?.closest("section");
    return card ? { name, heading, card } : null;
  };

  const pressable = (within) => shown("button, a, [role=button], [role=menuitem]").filter((node) => !within || within.contains(node));
  const found = (nodes) => nodes.filter(isOnTop).map((node) => [node, null]);
  const dialogs = () => shown("[role=dialog], [role=alertdialog], dialog, .artdeco-modal");
  const fieldIn = (form) => shown("textarea").find((node) => form?.contains(node));
  const shownByForm = (globalThis.shownByForm ??= new WeakMap());

  const keep = (form) => {
    const { names, strange, fields } = shownByForm.get(form);
    const roots = verbs.everyRoot(form);
    const drawnIn = (selector) => roots.flatMap((root) => [...root.querySelectorAll(selector)]).filter(verbs.drawn);
    const shownIn = roots.flatMap((root) => (root === form ? [form] : [...root.children].filter(verbs.drawn)));
    const offers = drawnIn("a, button").map((node) => words(node.innerText)).filter((text) => /\bPremium\b/.test(text));
    const text = offers.reduce((rest, offer) => rest.replace(offer, "\n"), words(shownIn.map((node) => node.innerText).join(" ")));
    for (const [, name] of text.matchAll(INVITEE)) names.add(name);
    const unknown = text.replace(INVITEE, "\n").replace(OF_A_FORM, "\n");
    for (const part of unknown.split("\n").map(words).filter(Boolean)) strange.add(part);
    drawnIn("textarea").slice(0, 1).forEach((field) => fields.add(field));
  };

  const everShownBy = (form) => {
    if (!shownByForm.has(form)) {
      shownByForm.set(form, { names: new Set(), strange: new Set(), fields: new Set() });
      new MutationObserver(() => keep(form)).observe(form, { subtree: true, childList: true, characterData: true, attributes: true });
      const inEachFrame = () => {
        keep(form);
        requestAnimationFrame(inEachFrame);
      };
      requestAnimationFrame(inEachFrame);
    }
    keep(form);
    return shownByForm.get(form);
  };

  const isInviteForm = (dialog) => words(dialog.innerText).includes("Add a note to your invitation");

  const ownForm = (name, handle) => {
    const forms = dialogs().filter(isInviteForm);
    const [form, another] = forms.filter((node) => !forms.some((inner) => inner !== node && node.contains(inner)));
    if (!form || another) return null;
    const { names, strange } = everShownBy(form);
    const [named, alsoNamed] = names;
    return named === name && !alsoNamed && strange.size === 0 && isAt(handle) && profile()?.name === name ? form : null;
  };

  const buttonIn = (form, label) => (form ? found(pressable(form).filter((node) => reads(node, label))).slice(0, 1) : []);
  const noteIn = (form, note) => {
    const field = fieldIn(form);
    return field ? [[field, written(field.value, note)]] : [];
  };

  const linked = (part, action, isOwn = () => true) => {
    const seen = new Map();
    for (const link of main()?.querySelectorAll(`a[href*="/${part}/"]`) ?? []) {
      const handle = handleOf(link, part);
      const name = nameOn(words(link.innerText));
      if (!handle || !isFilled(name) || seen.has(handle)) continue;
      let card = link;
      for (let up = 0; up < 8 && card.parentElement && !action.test(card.innerText); up += 1) card = card.parentElement;
      const one = { link, handle, name, card };
      if (isOwn(one)) seen.set(handle, one);
    }
    return [...seen.values()];
  };

  const linesIn = (card) => {
    const furniture = /^(View |Status is |Connect$|Message$|Follow$|Following$|Pending$|[•·]|[123](st|nd|rd))|mutual connection|degree connection/;
    return card.innerText.split("\n").map(words).filter((line) => line && !furniture.test(line));
  };

  const linesOf = ({ card, name }) => linesIn(card).filter((line) => !line.startsWith(name));

  const nameOn = (line) => line.split(/ [•·] /)[0];

  const people = (action) => {
    const isOwn = ({ card, name }) => nameOn(linesIn(card)[0] ?? "") === name;
    const cards = linked("in", action, isOwn).filter(({ card }) => (card.innerText.match(/[•·] ?[123](st|nd|rd)\b/g) ?? []).length < 2);
    return cards.filter(({ link }, at) => !cards.slice(0, at).some(({ card }) => card.contains(link)));
  };

  const degreeOf = (text) => Number(text.match(/[•·] ?([123])(st|nd|rd)\b/)?.[1] ?? 0) || null;

  const boxes = () => shown(".msg-form__contenteditable, [contenteditable=true][role=textbox]");

  const isSeen = (node) =>
    getComputedStyle(node).display === "contents"
      ? isSeen(node.parentElement ?? node.getRootNode().host)
      : verbs.drawn(node) && node.checkVisibility({ opacityProperty: true });

  const partsOf = (text, name) => (text === name ? [name] : text.split(/[•·()]/).map(words).filter(Boolean));

  const isOfThemAlone = (texts, name, headline) => {
    const parts = texts.flatMap((text) => (text === headline ? [text] : partsOf(text, name)));
    const isPronoun = (part, at) => PRONOUNS.test(part) && parts[at - 1] === name;
    return parts.every((part, at) => part === name || part === headline || OF_NOBODY.test(part) || isPronoun(part, at));
  };

  const headOf = (chat, box) => {
    const inRootOfBox = (node) => (node.getRootNode() === box.getRootNode() ? node : inRootOfBox(node.getRootNode().host));
    const isOver = (node) => box.compareDocumentPosition(inRootOfBox(node)) & Node.DOCUMENT_POSITION_PRECEDING;
    const all = [chat, ...verbs.everyRoot(chat).flatMap((root) => [...root.querySelectorAll("*")])];
    const nodes = all.filter((node) => isOver(node) && !inRootOfBox(node).closest(SAID));
    const ownText = (node) => [...node.childNodes].filter((part) => part.nodeType === Node.TEXT_NODE && isOver(part)).map((part) => part.data);
    const textOf = (node) => words(node.localName === "input" ? node.value : ownText(node).join(""));
    const isDay = (node) => inRootOfBox(node).closest(LIST) && DAY.test(textOf(node));
    return {
      texts: nodes.filter((node) => isSeen(node) && !isDay(node)).map(textOf),
      links: nodes.filter((node) => node.matches("a[href]")),
      pictures: nodes.filter((node) => node.localName === "img").map((picture) => words(picture.alt)),
    };
  };

  const chatWith = (name) => {
    const chats = boxes().flatMap((box) => {
      const chat = verbs.find(CHAT).find((node) => node.contains(box));
      const head = chat && headOf(chat, box);
      return head?.texts.some((text) => partsOf(text, name).includes(name)) ? [{ box, chat, head }] : [];
    });
    return chats.length === 1 ? chats[0] : null;
  };

  const headlineOf = ({ heading, card, name }) => {
    let block = heading;
    while (block !== card && !degreeOf(words(block.innerText))) block = block.parentElement;
    const lines = block.innerText.split("\n").map(words);
    const next = block.nextElementSibling;
    return isOfThemAlone(lines, name) && next?.localName === "p" ? words(next.innerText) : null;
  };

  const ownMessages = (handle) => {
    const card = isAt(handle) ? profile()?.card : null;
    const isOwn = (link) => card?.contains(link) && !link.hasAttribute("aria-label") && reads(link, "Message");
    return shown('a[href*="/messaging/compose/"]').filter(isOwn);
  };

  const leadsTo = (handle, id) => (link) => {
    if (!/^(https?:)?[/]/.test(link.getAttribute("href"))) return false;
    const [, kind, to] = (link.pathname ?? "").split("/").map(decodeURIComponent);
    return /^in$/i.test(kind) && Boolean(to) && (to.toLowerCase() === handle.toLowerCase() || to === id);
  };

  const ownChat = (name, handle, id) => {
    const [person, chat] = [isAt(handle) ? profile() : null, chatWith(name)];
    if (person?.name !== name || !chat) return null;
    const { texts, links, pictures } = chat.head;
    const isOfThem = (alt) => alt === "" || alt === name;
    const isLinkedToThem = links.some(isSeen) && links.every(leadsTo(handle, id));
    return isLinkedToThem && isOfThemAlone(texts, name, headlineOf(person)) && pictures.every(isOfThem) ? chat : null;
  };

  const written = (holds, text) => {
    const [held, ask] = [words(holds), words(text)];
    return { is_whole: held === ask, is_start: ask.startsWith(held) };
  };

  const linesWith = (name) => {
    const { chat } = chatWith(name) ?? {};
    return shown("[class*=msg-s-event-listitem__body]").filter((body) => chat?.contains(body));
  };

  const talks = () => shown("li[class*=conversation-listitem]").map((item) => [item, words(item.querySelector("[class*=participant-names]")?.innerText)]);

  const ownInvites = (handle) =>
    shown(INVITE).filter((link) => new URL(link.href).searchParams.get("vanityName")?.toLowerCase() === handle.toLowerCase());

  return {
    warnings: () => drawn("[role=alert], [role=alertdialog], [role=dialog], dialog, .artdeco-modal").map((node) => [node, words(node.innerText).slice(0, 2000)]),

    me: () => {
      const name = words(drawn(".global-nav__me img[alt]")[0]?.alt).replace(/^Photo of /, "");
      return isFilled(name) ? { name } : null;
    },

    through: () => (/^\/(login|uas|checkpoint|authwall|signup)/.test(location.pathname) || !isPage ? null : true),

    drawn: () => (main() ? true : null),

    results: () => {
      if (main()?.querySelector('a[href*="/in/"], a[href*="/company/"]')) return true;
      return /No (results|conversations|messages)/i.test(words(main()?.innerText)) ? false : null;
    },

    staff: () => {
      const link = main()?.querySelector('a[href*="currentCompany="]');
      return link ? new URL(link.href).searchParams.get("currentCompany") : null;
    },

    ofCompany: () => (isPage && new URLSearchParams(location.search).has("currentCompany") ? true : null),

    inbox: () => (talks().length > 0 || /No (conversations|messages)/i.test(words(main()?.innerText)) ? true : null),

    cards: () =>
      people(/\b(Connect|Message|Follow|Pending)\b/).map((one) => {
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

    profile: (handle) => {
      const person = profile();
      if (!person) return null;
      return {
        name: person.name,
        is_theirs: isAt(handle),
        degree: degreeOf(words(person.card.innerText)),
        is_invited: pressable(person.card).some((node) => names(node).some((text) => /^Pending\b/.test(text))),
      };
    },

    invite: (handle) => found(ownInvites(handle)).slice(0, 1),

    unknownInvite: (name, handle) => {
      const isTheirs = ([text, label]) => (label === "" ? text === "Connect" : label === `Invite ${name} to connect`);
      const unknown = pressable().filter((node) => isTheirs(names(node)) && !node.matches(INVITE));
      return [...ownInvites(handle), ...unknown].map((node) => [node, null]);
    },

    more: () => {
      const card = profile()?.card;
      return found(pressable().filter((node) => card?.contains(node) && (reads(node, "More") || reads(node, "More actions")))).slice(0, 1);
    },

    form: (name, handle) => {
      const own = ownForm(name, handle);
      const form = own ?? dialogs()[0];
      if (!form) return null;
      const { names, strange } = everShownBy(form);
      const bare = pressable(form).find((node) => reads(node, "Send without a note"));
      const canNote = pressable(form).some((node) => reads(node, "Add a note"));
      const isLoaded = own ? Boolean(bare) || canNote : strange.size > 0 || [...names].some((one) => one !== name);
      if (!isLoaded) return null;
      return {
        text: words(form.innerText).slice(0, 2000),
        is_theirs: own !== null,
        asks_for_email: verbs.everyRoot(form).some((root) => root.querySelector("input[type=email]")),
        can_send: Boolean(bare) && !bare.matches(":disabled, [aria-disabled=true]"),
        can_note: canNote,
      };
    },

    noForm: () => (isPage && dialogs().length === 0 ? true : null),

    button: (label, name, handle) => buttonIn(ownForm(name, handle), label),

    strange: () => dialogs().filter(isInviteForm).flatMap((form) => [...everShownBy(form).strange].map((text) => [form, text.slice(0, 300)])),

    fields: (name, handle) => {
      const form = ownForm(name, handle);
      return form ? [[form, everShownBy(form).fields.size]] : [];
    },

    note: (name, handle, note) => noteIn(ownForm(name, handle), note).filter(([, { is_start }]) => is_start),

    sendNote: (name, handle, note) => {
      const form = ownForm(name, handle);
      return noteIn(form, note).some(([, { is_whole }]) => is_whole) ? buttonIn(form, "Send") : [];
    },

    invited: () => (location.pathname.includes("/invitation-manager/") ? linked("in", /\bWithdraw\b/).map(({ link, handle }) => [link, handle]) : []),

    listed: () => (location.pathname.includes("/invitation-manager/") && /\bSent\b/.test(main()?.innerText ?? "") ? true : null),

    chats: () => found(pressable().filter((node) => names(node).some((name) => /^Close your .*conversation/.test(name)))).slice(0, 1),

    message: (handle) => {
      const own = ownMessages(handle);
      if (new Set(own.map((link) => link.href)).size !== 1) return [];
      const id = new URL(own[0].href).searchParams.get("recipient") ?? "";
      return own.filter(isOnTop).slice(0, 1).map((link) => [link, id]);
    },

    box: () => boxes().map((box) => [box, null]),

    chatWith: (name) => (chatWith(name) ? true : null),

    ownChat: (name, handle, id, text) => {
      const chat = ownChat(name, handle, id);
      return chat ? written(chat.box.innerText, text) : null;
    },

    held: (name, handle, id, text) => {
      const chat = ownChat(name, handle, id);
      return chat ? [[chat.box, written(chat.box.innerText, text)]] : [];
    },

    writeIn: (name, handle, id, text) => {
      const chat = ownChat(name, handle, id);
      return chat && written(chat.box.innerText, text).is_start ? [[chat.box, null]] : [];
    },

    send: (name, handle, id, text) => {
      const own = ownChat(name, handle, id);
      if (!own || !written(own.box.innerText, text).is_whole) return [];
      return found(shown("button").filter((node) => own.chat.contains(node) && reads(node, "Send"))).slice(0, 1);
    },

    said: (name) => (linesWith(name).length > 0 ? true : null),

    lines: (name) => {
      let from = "";
      return linesWith(name).map((body) => {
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
