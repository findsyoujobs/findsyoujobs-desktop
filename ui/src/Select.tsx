import type { ReactNode } from "react";
import { Icon } from "./icons";

type Props = { name?: string; labelledBy?: string; describedBy?: string | undefined; value: string; tall?: boolean; pick: (value: string) => void; children: ReactNode };

export function Select({ name, labelledBy, describedBy, value, tall = false, pick, children }: Props) {
  return (
    <div className="relative">
      <select
        aria-label={name}
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
        value={value}
        onChange={({ target }) => pick(target.value)}
        className={`w-full appearance-none truncate bg-fill ps-3 pe-8 ${tall ? "h-[42px] rounded-[10px] text-14 font-medium" : "h-[34px] rounded-[9px] text-13 font-semibold"}`}
      >
        {children}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3">
        <Icon name="down" size={15} />
      </span>
    </div>
  );
}

/** A filter over a list, with its name inside the control, such as "State Any". */
export function Pick({ words, value, pick, children }: { words: string; value: string; pick: (value: string) => void; children: ReactNode }) {
  return (
    <label className="relative flex h-9 items-center gap-1.5 rounded-[10px] bg-panel ps-2.5 text-13 text-ink3 shadow-flat">
      {words}
      <select value={value} onChange={({ target }) => pick(target.value)} className="h-full max-w-[180px] appearance-none truncate pe-8 font-semibold text-ink">
        {children}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center">
        <Icon name="down" size={15} />
      </span>
    </label>
  );
}
