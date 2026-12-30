export const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-[13px] text-[13px] font-semibold shadow-flat disabled:opacity-50";
export const strong = "min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white disabled:opacity-50";

/** A `ref` for a message that shows while the page is scrolled past its place. */
export function intoView(shown: HTMLElement | null): void {
  shown?.scrollIntoView({ block: "nearest" });
}
