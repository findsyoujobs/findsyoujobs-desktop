import type { CSSProperties } from "react";

function hue(company: string): number {
  return [...company].reduce((hash, letter) => (hash * 31 + (letter.codePointAt(0) ?? 0)) % 360, 7);
}

/** A company's first letter on a tile, in the same hue on every screen. */
export function Avatar({ company, size }: { company: string; size: "row" | "header" }) {
  const [letter] = company.trim();
  return (
    <span
      aria-hidden="true"
      style={{ "--hue": hue(company) } as CSSProperties}
      className={`avatar grid shrink-0 place-items-center font-extrabold ${
        size === "row" ? "size-10 rounded-[10px] text-[16px]" : "size-14 rounded-[14px] text-[22px]"
      }`}
    >
      {letter?.toLocaleUpperCase()}
    </span>
  );
}
