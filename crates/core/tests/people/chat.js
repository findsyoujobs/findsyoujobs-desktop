(chat) => {
  const bubble = document.createElement("div");
  bubble.className = "msg-overlay-conversation-bubble";
  bubble.innerHTML = `
    <header><h2></h2><p class="presence"></p><button aria-label="Close your conversation"></button></header>
    <div class="pills"></div>
    <div class="card"><a><img width="40" height="40"><span class="who"></span></a><span> · 1st</span><p class="headline"></p></div>
    <ul class="msg-s-message-list"></ul>
    <form><div class="msg-form__contenteditable" contenteditable="true" role="textbox" style="min-height: 40px"></div>
      <button type="button">Send</button></form>`;
  bubble.style.cssText = "position: fixed; right: 0; bottom: 0; width: 360px; z-index: 9; background: white";
  const part = (selector) => bubble.querySelector(selector);
  const box = part("[contenteditable]");
  const pill = (name) => Object.assign(document.createElement("span"), { className: "pill", textContent: name });
  const line = ({ from, text }) => {
    const item = document.createElement("li");
    item.className = "msg-s-message-list__event";
    item.innerHTML = '<span class="msg-s-message-group__name"></span><p class="msg-s-event-listitem__body"></p>';
    item.querySelector("span").textContent = from;
    item.querySelector("p").textContent = text;
    return item;
  };
  const show = ({ to = "", head, presence = "", pills = [], card = null, lines = [] }) => {
    bubble.dataset.to = to;
    part("h2").textContent = head;
    part(".presence").textContent = presence;
    part(".pills").replaceChildren(...pills.map(pill));
    part(".card").hidden = card === null;
    part(".who").textContent = card?.name;
    part(".card img").alt = card?.name;
    part(".card a").toggleAttribute("href", Boolean(card?.handle));
    if (card?.handle) part(".card a").href = `/in/${card.handle}/`;
    part(".headline").textContent = card?.headline;
    part("ul").replaceChildren(...lines.map(line));
  };
  show(chat);
  const names = () => (part("h2").textContent === "New message" ? part(".pills").innerText : part("h2").textContent);
  const to = () => bubble.dataset.to || names();
  box.addEventListener("input", () => fetch(`/did/letter?to=${encodeURIComponent(to())}`, { method: "POST", body: box.innerText }));
  part("header button").onclick = () => bubble.remove();
  const sends = () => {
    const [with_whom, text] = [to(), box.innerText];
    fetch(`/did/message?to=${encodeURIComponent(with_whom)}`, { method: "POST", body: text });
    box.replaceChildren();
    show({ head: with_whom, presence: "Mobile • 43m ago", lines: [{ from: "w82 w83", text }] });
  };
  part("form button").onclick = () => bubble.sends();
  if (chat.becomes) addEventListener("mousemove", () => box.innerText.trim() && show(chat.becomes), { capture: true, once: false });
  Object.assign(bubble, { box, show, sends });
  const host = document.body.appendChild(document.createElement("div"));
  host.attachShadow({ mode: "open" }).append(bubble);
  return bubble;
}
