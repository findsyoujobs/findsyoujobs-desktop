import type { ReactNode } from "react";
import { Icon } from "./icons";

type Props = { name?: string; labelledBy?: string; describedBy?: string | undefined; value: string; pick: (value: string) => void; children: ReactNode };

export function Select({ name, labelledBy, describedBy, value, pick, children }: Props) {
  return (
    <div className="relative">
      <select
        aria-label={name}
        aria-labelledby={labelledBy}
        aria-describedby={describedBy}
        value={value}
        onChange={({ target }) => pick(target.value)}
        className="h-[34px] w-full appearance-none truncate rounded-[9px] bg-fill ps-3 pe-8 text-[13px] font-semibold"
      >
        {children}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3">
        <Icon name="down" size={15} />
      </span>
    </div>
  );
}
