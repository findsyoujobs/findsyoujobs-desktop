import type { ResumeWarning } from "../api/types";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";

type Props = { t: Translate; markdown: string; warnings: ResumeWarning[] };

function plain(line: string | undefined): string | undefined {
  return line?.replace(/^[\s#>*+-]+/, "").replaceAll("**", "").trim();
}

/** What the resume check found, each with the words of the line it is on. */
export function Check({ t, markdown, warnings }: Props) {
  if (warnings.length === 0) {
    return (
      <p className="flex items-center gap-2 rounded-[14px] bg-goodSoft px-[15px] py-3 text-[13px] font-bold text-goodInk">
        <Icon name="check" size={15} />
        {t("resume.check.clean")}
      </p>
    );
  }
  const lines = markdown.split("\n");
  return (
    <section aria-labelledby="resume-check" className="flex shrink-0 items-start gap-3 rounded-[14px] bg-warnSoft px-[15px] py-[13px]">
      <span className="pt-px text-warnInk">
        <Icon name="alert" size={17} />
      </span>
      <div className="min-w-0 flex-1">
        <h2 id="resume-check" className="text-[13.5px] font-extrabold text-warnInk">
          {t("resume.check.title")}
        </h2>
        <ul className="mt-1.5 flex flex-col gap-1.5 text-[12.5px] leading-[1.5]">
          {warnings.map(({ code, line }, index) => (
            <li key={index}>
              <p className="font-bold">{t(`resume.check.${code === "unreadable" && line === null ? "picture" : code}`)}</p>
              {line !== null && (
                <p dir="auto" className="truncate text-ink2">
                  {plain(lines[line - 1])}
                </p>
              )}
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
