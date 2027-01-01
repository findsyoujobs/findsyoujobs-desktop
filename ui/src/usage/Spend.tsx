import type { Used } from "../api/types";
import { dollars } from "../dollars";
import type { Ready } from "../shell";

/** Dollars, or why there are none. An amount nobody knows never shows as $0.00. */
export function Spend({ shell: { t, settings }, used: { paid, unpriced, plan, spend_usd } }: { shell: Ready; used: Used }) {
  if (paid === 0 && unpriced > 0) return <span className="text-warnInk">{t("usage.source.unknown")}</span>;
  if (paid === 0 && plan > 0) return <span className="text-accText">{t("usage.source.plan")}</span>;
  return dollars(settings.language, spend_usd);
}
