import type { ReactNode } from "react";

type RowProps = { title: string; titleId: string; children: ReactNode };

export function Card({ children }: { children: ReactNode }) {
  return <div className="shrink-0 rounded-2xl bg-panel shadow-cardSh">{children}</div>;
}

export function Row({ title, titleId, children }: RowProps) {
  return (
    <div className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      <div className="min-w-0 flex-[1_1_180px]">
        <p id={titleId} className="text-[14.5px] font-semibold">
          {title}
        </p>
      </div>
      {children}
    </div>
  );
}
