import { useId } from "react";
import { count } from "../discover/words";
import { dot } from "../settings/controls";
import type { Ready } from "../shell";

type Props = { shell: Ready; applies: boolean; pick: (applies: boolean) => void };

/** The 1 question about autopilot, with both answers side by side. */
export function AutopilotBody({ shell: { t, settings }, applies, pick }: Props) {
  const id = useId();
  const answers = [
    { name: "yes", value: true, title: t("onboarding.autopilot.yes"), line: t("onboarding.autopilot.yes_line", { score: count(settings.language, settings.autopilot_min_score) }) },
    { name: "no", value: false, title: t("onboarding.autopilot.no", { button: t("referrals.apply_now") }), line: t("onboarding.autopilot.no_line") },
  ] as const;
  return (
    <fieldset>
      <legend className="pb-3.5 text-14 leading-1.55 text-ink2">{t("onboarding.autopilot.question")}</legend>
      <div className="grid grid-cols-2 gap-2.5">
        {answers.map(({ name, value, title, line }) => (
          <label key={name} className={`flex items-start gap-2.5 rounded-xl px-3.5 py-[13px] ${value === applies ? "inset-ring-[1.5px] inset-ring-acc" : "inset-ring inset-ring-line"}`}>
            <input type="radio" name="applies" aria-label={title} aria-describedby={`${id}-${name}`} checked={value === applies} onChange={() => pick(value)} className={`mt-px ${dot}`} />
            <span className="flex min-w-0 flex-col gap-1">
              <span className="text-14 font-bold">{title}</span>
              <span id={`${id}-${name}`} className="text-12.5 leading-1.45 text-ink2">
                {line}
              </span>
            </span>
          </label>
        ))}
      </div>
    </fieldset>
  );
}
