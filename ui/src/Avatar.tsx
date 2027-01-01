import type { CSSProperties } from "react";
import { Icon, type IconName } from "./icons";

const sizes = { side: "size-[26px] rounded-lg text-12 font-extrabold", card: "size-[30px] rounded-[9px] text-13 font-extrabold", row: "size-10 rounded-[10px] text-15 font-bold", live: "size-9 rounded-[10px] text-15 font-extrabold", detail: "size-10 rounded-[11px] text-16 font-extrabold", header: "size-14 rounded-[14px] text-22 font-extrabold", person: "size-10 rounded-full text-15 font-extrabold" };

function hueOf(company: string): number {
  return Array.from(company).reduce((hue, letter) => (hue * 31 + (letter.codePointAt(0) ?? 0)) % 360, 0);
}

/** The first letter of a company, or the first of each of 2 names of a person, in a colour that stays the same for them. */
export function Avatar({ company, size }: { company: string; size: keyof typeof sizes }) {
  const names = size === "person" ? company.split(" ").slice(0, 2) : [company];
  const initial = names.map(([letter]) => letter ?? "").join("");
  return (
    <span aria-hidden="true" style={{ "--hue": hueOf(company) } as CSSProperties} className={`avatar grid shrink-0 place-items-center ${sizes[size]}`}>
      {initial.toUpperCase()}
    </span>
  );
}

/** Stands in for an avatar where the app's own work belongs to no company. */
export function WorkMark({ icon, size }: { icon: IconName; size: "side" | "live" }) {
  return (
    <span aria-hidden="true" style={{ "--hue": 220 } as CSSProperties} className={`avatar grid shrink-0 place-items-center ${sizes[size]}`}>
      <Icon name={icon} size={size === "side" ? 14 : 18} />
    </span>
  );
}
