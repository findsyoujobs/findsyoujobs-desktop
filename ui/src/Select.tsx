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
