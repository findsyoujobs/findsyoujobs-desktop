import type { ReactNode } from "react";
import { Dialog } from "./Dialog";
import { Icon } from "./icons";

export type Place = { top: number; insetInlineEnd: number };
type Item = { name: string; tip: string; go: () => void };

/** Where a menu of `button` stands: under it, at its end. */
export function under(button: HTMLElement): Place {
  const { x, y, width, height } = button.getBoundingClientRect();
  return { top: y + height + 4, insetInlineEnd: document.documentElement.dir === "rtl" ? x : innerWidth - x - width };
}

/** The dots of a "More" button. */
export function Dots() {
  return (
    <span className="rotate-90">
      <Icon name="more" size={14} />
    </span>
  );
}

/** What "More" holds. `children` stands above the items. */
export function Menu({ name, place, items, close, children }: { name: string; place: Place; items: readonly Item[]; close: () => void; children?: ReactNode }) {
  return (
    <Dialog name={name} popover place={place} panel="absolute flex min-w-[170px] max-w-80 flex-col gap-1 rounded-[10px] p-1" close={close}>
      {children}
      {items.map((item) => (
        <button key={item.name} type="button" title={item.tip} onClick={item.go} className="min-h-9 rounded-[7px] px-2.5 text-start text-13 font-semibold">{item.name}</button>
      ))}
    </Dialog>
  );
}
