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
  const did = (kind) => fetch(`/did/${kind}?to=${form.to}`, { method: "POST", body: note()?.value ?? "" });
  const names = (name, handle) => {
    form.to = handle;
    words.textContent = `Personalize your invitation to ${name} by adding a note. LinkedIn members are more likely to accept invitations that include a note.`;
  };
  const takes_a_note = (text = "") => {
    heading.textContent = "Add a note to your invitation";
    words.textContent = "3 personalized invitations remaining for this month. Please limit personal note to 300 characters.";
    field.innerHTML = `<textarea rows="4" cols="40"></textarea><span></span>
      <button type="button">Send unlimited, longer invites with Premium. Subscribers have 250 more connections on average by month 3. Reactivate Premium</button>`;
    const counts = () => (field.querySelector("span").textContent = `${note().value.length}/200`);
    note().value = text;
    counts();
    note().addEventListener("input", counts);
    note().addEventListener("input", () => did("letter"));
    label("Cancel", "Send");
  };
  names(name, handle);
  heading.textContent = "Add a note to your invitation?";
  label("Add a note", "Send without a note");
  first.onclick = () => (note() ? form.remove() : takes_a_note());
  second.onclick = () => {
    did("invite");
    localStorage.sent = form.to;
    form.remove();
  };
  document.body.append(form);
  return Object.assign(form, { names, note, takes_a_note });
}
