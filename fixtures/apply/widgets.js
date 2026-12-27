const [, system, scenario] = location.pathname.split("/");
const home = `/${system}/${scenario}`;
const state = new Map();
const files = new Map();
const checks = [];

const make = (markup) => {
  const template = document.createElement("template");
  template.innerHTML = markup.trim();
  return template.content.firstElementChild;
};

const drawnSoon = () => new Promise((drawn) => requestAnimationFrame(() => drawn()));

const keep = (input, name) => {
  input.addEventListener("input", () => state.set(name, input.value));
  return input;
};

const send = async (more = {}) => {
  const form = new FormData();
  for (const [name, value] of [...state, ...Object.entries(more)]) {
    for (const one of [value].flat()) form.append(name, one);
  }
  for (const [name, file] of files) form.append(name, file);
  return fetch(`${home}/submit`, { method: "POST", body: form });
};

const wanted = (option, typed) => option.toLowerCase().includes(typed.toLowerCase());

const PEOPLE = ["Pune, Maharashtra, India", "Pune, Wayne County, Indiana, United States", "Mumbai, Maharashtra, India", "London, England, United Kingdom"];

const reactSelect = ({ id, label, required = false, options = [], multiple = false, load, shows = (option) => option, chosen = () => {} }) => {
  const star = required ? '<span aria-hidden="true">*</span>' : "";
  const box = make(`
    <div class="select"><div class="select__container">
      <label id="${id}-label" for="${id}" class="label select__label">${label}${star}</label>
      <div class="select-shell remix-css-b62m3t-container">
        <span id="react-select-${id}-live-region" class="remix-css-7pg0cj-a11yText"></span>
        <div><div class="select__control">
          <div class="select__value-container${multiple ? " select__value-container--is-multi" : ""}">
            <div class="select__placeholder">Select...</div>
            <div class="select__input-container"><input class="select__input" autocomplete="off" id="${id}" type="text" role="combobox"
              aria-autocomplete="list" aria-expanded="false" aria-haspopup="true" aria-labelledby="${id}-label" aria-required="${required}"></div>
          </div>
          <div class="select__indicators"><button type="button" class="icon-button" aria-label="Toggle flyout" tabindex="-1">v</button></div>
        </div></div>
        ${required ? '<input required tabindex="-1" aria-hidden="true" class="remix-css-1a0ro4n-requiredInput" value="">' : ""}
      </div>
    </div></div>`);
  const control = box.querySelector(".select__control");
  const shell = box.querySelector(".select-shell");
  const values = box.querySelector(".select__value-container");
  const input = box.querySelector(".select__input");
  const picked = [];
  let menu = null;
  let focused = 0;
  const close = () => {
    menu?.remove();
    menu = null;
    input.setAttribute("aria-expanded", "false");
    input.removeAttribute("aria-controls");
  };
  const clear = () => {
    input.value = "";
  };
  const show = () => {
    for (const old of values.querySelectorAll(".select__placeholder, .select__single-value, .select__multi-value")) old.remove();
    const items = picked.map((option) =>
      multiple
        ? make(`<div class="select__multi-value"><div class="select__multi-value__label">${option}</div><div role="button" class="select__multi-value__remove" aria-label="Remove ${option}">x</div></div>`)
        : make(`<div class="select__single-value">${shows(option)}</div>`),
    );
    values.prepend(...(items.length ? items : [make('<div class="select__placeholder">Select...</div>')]));
  };
  const choose = (option) => {
    if (!multiple) picked.length = 0;
    if (!picked.includes(option)) picked.push(option);
    state.set(id, multiple ? [...picked] : option);
    clear();
    close();
    show();
    chosen(option);
  };
  const open = async () => {
    close();
    menu = make('<div class="select__menu"><div class="select__menu-list" role="listbox"><div class="select__menu-notice select__menu-notice--loading">Loading...</div></div></div>');
    const list = menu.firstElementChild;
    list.id = `react-select-${id}-listbox`;
    shell.append(menu);
    input.setAttribute("aria-expanded", "true");
    input.setAttribute("aria-controls", list.id);
    const mine = menu;
    const offered = load ? await load(input.value) : options.filter((option) => wanted(option, input.value));
    if (mine !== menu) return;
    focused = 0;
    list.replaceChildren(
      ...offered.map((option, at) => {
        const item = make(`<div class="select__option" role="option" id="react-select-${id}-option-${at}" tabindex="-1">${option}</div>`);
        item.addEventListener("click", () => choose(option));
        return item;
      }),
    );
    if (!offered.length) list.append(make('<div class="select__menu-notice select__menu-notice--no-options">No options</div>'));
  };
  control.addEventListener("mousedown", (event) => {
    if (event.target.closest(".select__multi-value__remove")) return;
    if (event.target !== input) event.preventDefault();
    input.focus();
    if (menu) close();
    else void open();
  });
  shell.addEventListener("mousedown", (event) => {
    if (menu?.contains(event.target)) event.preventDefault();
  });
  input.addEventListener("input", () => void open());
  input.addEventListener("keydown", (event) => {
    if (event.key === "ArrowDown") {
      if (menu) focused += 1;
      else void open();
    }
    if (event.key === "Escape") {
      close();
      clear();
    }
    if (menu && (event.key === "Enter" || event.key === "Tab")) {
      event.preventDefault();
      menu.querySelectorAll("[role=option]")[focused]?.click();
    }
  });
  input.addEventListener("blur", () => {
    close();
    clear();
  });
  return box;
};
