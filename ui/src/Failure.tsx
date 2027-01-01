import { CoreError } from "./api/client";
import type { ErrorCode } from "./api/types";
import type { Translate } from "./i18n/i18n";
import { Hint } from "./Hint";
import { Icon } from "./icons";

type Props = { t: Translate; title: string; holds?: string; error: unknown; line?: string | undefined; again?: string; retry?: () => void; cost?: string | undefined; isWarning?: boolean };

/** The errors that this copy of the app causes. The user can only pass on what the core says about them, so the screen shows it. */
const oursToFix: ReadonlySet<ErrorCode> = new Set(["mail_app_refused", "mail_unregistered"]);

/** What went wrong and what the user can do about it. `cost` names the paid call that `retry` starts. */
export function Failure({ t, title, holds, error, line, again, retry, cost, isWarning = false }: Props) {
  const { code, detail } = error instanceof CoreError ? error : {};
  const sentence = line ?? t(`error.${code ?? "unexpected"}`);
  return (
    <div role="alert" className={`rounded-[14px] px-4 py-3.5 ${isWarning ? "bg-warnSoft" : "bg-badSoft"}`}>
      <h2 className={`flex items-center gap-2 text-14 font-extrabold ${isWarning ? "text-warnInk" : "text-bad"}`}>
        <Icon name="alert" size={17} />
        {title}
      </h2>
      <p className="mt-1.5 text-13.5 leading-1.55">{holds === undefined ? sentence : `${holds} ${sentence}`}</p>
      {retry && (
        <Hint words={cost ?? ""}>
          {(hint) => (
            <button type="button" aria-describedby={hint} onClick={retry} className="mt-2.5 min-h-[34px] rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white">
              {again}
            </button>
          )}
        </Hint>
      )}
      {code && (
        <p className="mt-2.5 font-mono text-11.5 wrap-anywhere text-ink2">
          {oursToFix.has(code) && (
            <span dir="ltr" className="block">
              {detail}
            </span>
          )}
          <span dir="ltr">{code}</span>
        </p>
      )}
    </div>
  );
}
