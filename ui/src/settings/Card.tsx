import type { ReactNode } from "react";
import { Icon, type IconName } from "../icons";
import { rowLine, rowName } from "./controls";

type RowProps = { title: ReactNode; titleId?: string; line?: string; tip?: string; icon?: IconName; accent?: boolean; children?: ReactNode };

export function Card({ children }: { children: ReactNode }) {
  return <div className="shrink-0 rounded-2xl bg-panel shadow-cardSh">{children}</div>;
}

/** 1 setting. `tip` shows while the pointer rests on the row. */
export function Row({ title, titleId, line, tip, icon, accent, children }: RowProps) {
  return (
    <div title={tip} className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      {icon && (
        <span className={`grid size-[30px] shrink-0 place-items-center rounded-[9px] ${accent ? "bg-accSoft text-accText" : "bg-fill text-ink3"}`}>
          <Icon name={icon} size={16} />
        </span>
      )}
      <div className="min-w-0 flex-[1_1_180px]">
        <p id={titleId} className={rowName}>
          {title}
        </p>
        {line && <p className={`mt-0.5 ${rowLine}`}>{line}</p>}
      </div>
      {children}
    </div>
  );
}

export function Group({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section aria-labelledby={id} className="flex shrink-0 flex-col gap-2">
      <h3 id={id} className="text-11 font-bold tracking-group text-mute uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}
