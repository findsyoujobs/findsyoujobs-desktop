import { CoreError } from "./api/client";
import type { Translate } from "./i18n/i18n";
import { Icon } from "./icons";

type Props = { t: Translate; title: string; holds?: string; error: unknown; line?: string | undefined; again?: string; retry?: () => void; cost?: string | undefined; isWarning?: boolean };

/** What went wrong and what the user can do about it. `cost` names the paid call that `retry` starts. */
export function Failure({ t, title, holds, error, line, again, retry, cost, isWarning = false }: Props) {
  const code = error instanceof CoreError ? error.code : undefined;
  const sentence = line ?? t(`error.${code ?? "unexpected"}`);
  return (
    <div role="alert" className={`rounded-[14px] px-4 py-3.5 ${isWarning ? "bg-warnSoft" : "bg-badSoft"}`}>
      <h2 className={`flex items-center gap-2 text-[14px] font-extrabold ${isWarning ? "text-warnInk" : "text-bad"}`}>
        <Icon name="alert" size={17} />
        {title}
      </h2>
      <p className="mt-1.5 text-[13.5px] leading-[1.55]">{holds === undefined ? sentence : `${holds} ${sentence}`}</p>
      {retry && (
        <button type="button" onClick={retry} className="mt-2.5 min-h-[34px] rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white">
          {again}
        </button>
      )}
      {retry && cost && <p className="mt-2 text-[12.5px] leading-[1.45] text-ink2">{cost}</p>}
      {code && (
        <p className="mt-2.5 font-mono text-[11.5px] text-ink2">
          <span dir="ltr">{code}</span>
        </p>
      )}
    </div>
  );
}
