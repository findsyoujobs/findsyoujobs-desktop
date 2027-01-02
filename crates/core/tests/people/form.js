(name, handle) => {
  const form = document.createElement("div");
  form.className = "artdeco-modal";
  form.setAttribute("role", "dialog");
  form.style.cssText = "position: fixed; left: 400px; top: 200px; width: 420px; z-index: 9; background: white";
  form.innerHTML = `<span>Dialog content start.</span><h2></h2><p></p><div class="field"></div>
    <button type="button"></button> <button type="button"></button><span>Dialog content end.</span>`;
  const [heading, words, field] = ["h2", "p", ".field"].map((selector) => form.querySelector(selector));
  const [first, second] = form.querySelectorAll("button");
  const label = (...labels) => ([first.textContent, second.textContent] = labels);
  const note = () => form.querySelector("textarea");
  const did = (kind) => fetch(`/did/${kind}?to=${form.dataset.to}`, { method: "POST", body: note()?.value ?? "" });
  const names = (name, handle) => {
    form.dataset.to = handle;
    words.textContent = `Personalize your invitation to ${name} by adding a note. Members are more likely to accept invitations that include a note.`;
  };
  const takes_a_note = (text = "") => {
    heading.textContent = "Add a note to your invitation";
    words.textContent = "3 personalized invitations remaining for this month. Please limit personal note to 300 characters.";
    field.innerHTML = '<textarea rows="4" cols="40"></textarea>0/200';
    note().value = text;
    note().addEventListener("input", () => did("letter"));
    label("Cancel", "Send");
  };
  names(name, handle);
  heading.textContent = "Add a note to your invitation?";
  label("Add a note", "Send without a note");
  first.onclick = () => (note() ? form.remove() : takes_a_note());
  const is_pending = () => {
    for (const link of document.querySelectorAll(`main a[href*="vanityName=${form.dataset.to}"]`)) link.textContent = "Pending";
  };
  const sends = () => {
    did("invite");
    localStorage.sent = form.dataset.to;
    is_pending();
    form.remove();
  };
  second.onclick = () => form.sends();
  document.body.append(form);
  return Object.assign(form, { names, note, takes_a_note, did, is_pending, sends });
}
