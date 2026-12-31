import type { KeyboardEvent, ReactNode } from "react";

type MenuProps = { name: string; foot: string; close: () => void; children: ReactNode };

/** The keyboard goes to the choice that holds now, and back to the composer once the menu closes. */
function takeKeyboard(menu: HTMLElement | null): () => void {
  const panel = menu?.closest("dialog");
  (menu?.querySelector<HTMLElement>("[aria-checked=true]") ?? menu)?.focus();
  return () => panel?.querySelector("input")?.focus();
}

const steps: Readonly<Record<string, number>> = { ArrowDown: 1, ArrowUp: -1 };

/** Choices above the composer. The arrows move between them. A choice, Escape or a click beside them closes them. */
export function Menu({ name, foot, close, children }: MenuProps) {
  function press(event: KeyboardEvent<HTMLElement>): void {
    const step = steps[event.key];
    if (event.key !== "Escape" && step === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    if (step === undefined) return close();
    const items = [...event.currentTarget.querySelectorAll("button")];
    const at = items.findIndex((item) => item === document.activeElement);
    items.at(at === -1 && step < 0 ? -1 : (at + step) % items.length)?.focus();
  }

  return (
    <>
      <div className="absolute inset-0 z-[6]" onClick={close} />
      <div role="menu" aria-label={name} tabIndex={-1} ref={takeKeyboard} onKeyDown={press} className="scroll-pane absolute inset-x-3.5 bottom-[86px] z-[7] flex max-h-[min(560px,calc(100%-100px))] max-w-[420px] flex-col gap-2.5 rounded-2xl bg-win py-3 ps-3 pe-0.5 shadow-winSh outline-none">
        <p className="text-12 font-bold tracking-menu text-ink3 uppercase">{name}</p>
        {children}
        <p className="text-11.5 leading-1.45 text-mute">{foot}</p>
      </div>
    </>
  );
}
