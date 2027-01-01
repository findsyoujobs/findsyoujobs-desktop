import { type ReactNode, useId, useState } from "react";

const edge = 8;

/** Keeps the hint under its control, or over it where the window ends, until Escape shuts it. */
function follow(hint: HTMLElement | null, shut: () => void): (() => void) | undefined {
  const control = hint?.previousElementSibling;
  if (!hint || !control) return undefined;
  const ends = new AbortController();
  const { signal } = ends;
  const place = (): void => {
    const box = control.getBoundingClientRect();
    const { width, height } = hint.getBoundingClientRect();
    const start = getComputedStyle(hint).direction === "rtl" ? box.x + box.width - width : box.x;
    const x = Math.max(edge, Math.min(start, window.innerWidth - width - edge));
    const y = box.bottom + height > window.innerHeight ? box.y - height : box.bottom;
    hint.style.inset = `${y}px auto auto ${x}px`;
  };
  place();
  window.addEventListener("scroll", place, { capture: true, signal });
  window.addEventListener("resize", place, { signal });
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Escape" || getComputedStyle(hint).visibility === "hidden") return;
      event.preventDefault();
      event.stopPropagation();
      shut();
    },
    { capture: true, signal },
  );
  return () => ends.abort();
}

/** What a control does and costs, once the pointer rests on it or the keyboard reaches it. The control takes the id for its `aria-describedby`. */
export function Hint({ words, children }: { words: string; children: (id: string | undefined) => ReactNode }) {
  const id = useId();
  const [by, setBy] = useState<"pointer" | "keyboard">();
  const shut = (): void => setBy(undefined);
  return (
    <span
      className="contents"
      onPointerEnter={() => setBy(by ?? "pointer")}
      onPointerLeave={shut}
      onFocus={({ target }) => target.matches(":focus-visible") && setBy("keyboard")}
      onBlur={shut}
      onClick={shut}
    >
      {children(words === "" ? undefined : id)}
      {words !== "" && (
        <span
          role="tooltip"
          id={id}
          hidden={by === undefined}
          ref={by && ((hint) => follow(hint, shut))}
          className={`fixed z-50 w-max max-w-[280px] py-1.5 ${by === "pointer" ? "after-a-rest" : ""}`}
        >
          <span className="block rounded-[9px] bg-win px-3 py-2 text-start text-12 leading-1.45 font-medium text-ink2 shadow-winSh">{words}</span>
        </span>
      )}
    </span>
  );
}
