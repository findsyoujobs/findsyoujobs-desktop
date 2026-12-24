import type { ReactNode } from "react";
import { Icon, type IconName } from "../icons";

type RowProps = { title: string; titleId?: string; line?: string; icon?: IconName; accent?: boolean; children?: ReactNode };

export function Card({ children }: { children: ReactNode }) {
  return <div className="shrink-0 rounded-2xl bg-panel shadow-cardSh">{children}</div>;
}

export function Row({ title, titleId, line, icon, accent, children }: RowProps) {
  return (
    <div className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      {icon && (
        <span className={`grid size-[30px] shrink-0 place-items-center rounded-[9px] ${accent ? "bg-accSoft text-accText" : "bg-fill text-ink3"}`}>
          <Icon name={icon} size={16} />
        </span>
      )}
      <div className="min-w-0 flex-[1_1_180px]">
        <p id={titleId} className="text-[14.5px] font-semibold">
          {title}
        </p>
        {line && <p className="mt-0.5 text-[12.5px] leading-[1.45] text-ink3">{line}</p>}
      </div>
      {children}
    </div>
  );
}
