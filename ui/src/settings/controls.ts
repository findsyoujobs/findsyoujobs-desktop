const button = "min-h-[34px] shrink-0 rounded-[9px] disabled:opacity-50";
const white = `${button} bg-panel px-[13px] font-semibold shadow-flat`;
const blue = `${button} bg-acc px-3.5 font-bold text-white`;

/** The buttons of a Settings section. */
export const quiet = `${white} text-12.5`;
export const strong = `${blue} text-12.5`;
/** The same buttons in an onboarding step, and where the app takes a resume file. */
export const stepQuiet = `${white} text-13`;
export const stepStrong = `${blue} text-13`;
/** The same buttons on My resume. */
export const pageQuiet = `${white} text-13.5`;
export const pageStrong = `${blue} text-13.5`;
/** A button on the card of a resume file. */
export const cardQuiet = "min-h-[30px] shrink-0 rounded-lg bg-fill px-2.5 text-13 font-semibold text-ink2 disabled:opacity-50";

export const field = "h-[34px] w-full rounded-[9px] bg-fill px-3 text-13 font-semibold placeholder:font-normal placeholder:text-ink3";

/** A radio button: a ring of 18 px with a dot of 10 px once it is picked, also in a window without the focus, where macOS greys its own. */
export const dot =
  "size-[18px] shrink-0 appearance-none rounded-full border-[1.5px] border-ring bg-clip-content p-[2.5px] checked:border-acc checked:bg-acc forced-colors:appearance-auto";

/** The name of a row in Settings, the line under it, and the line under a card. `rowNote` is `rowLine` without its colour. */
export const rowName = "text-14.5 font-semibold";
export const rowNote = "text-12.5 leading-1.45";
export const rowLine = `${rowNote} text-ink3`;
export const foot = "text-12 leading-1.5 text-ink3";

/** A `ref` for a message that shows while the page is scrolled past its place. */
export function intoView(shown: HTMLElement | null): void {
  shown?.scrollIntoView({ block: "nearest" });
}
