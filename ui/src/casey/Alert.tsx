import type { Hold, KnownProvider } from "../api/types";
import { count } from "../discover/words";
import { Icon, type IconName } from "../icons";
import { stepQuiet, stepStrong } from "../settings/controls";
import { fixWords, whyNot } from "../settings/Providers";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";

export type Place = "usage" | "models";
type AlertProps = { isBad?: boolean; icon: IconName; title: string; body: string; foot: string; actions: readonly { words: string; go: () => void }[] };

/** What stopped Casey, and what the user can do about it. */
function Alert({ isBad = false, icon, title, body, foot, actions }: AlertProps) {
  return (
    <section role="alert" className={`flex flex-col gap-[9px] rounded-[14px] p-3 ring-1 ${isBad ? "bg-badSoft ring-bad" : "bg-warnSoft ring-warnInk"}`}>
      <h3 className={`flex items-center gap-2 text-13.5 font-extrabold ${isBad ? "text-bad" : "text-ink3"}`}>
        <Icon name={icon} size={16} />
        {title}
      </h3>
      {body !== "" && <p className="text-13 leading-1.5 text-ink2">{body}</p>}
      <div className="flex flex-wrap gap-2">
        {actions.map(({ words, go }, place) => (
          <button key={words} type="button" onClick={go} className={place === 0 ? stepStrong : stepQuiet}>
            {words}
          </button>
        ))}
      </div>
      {foot !== "" && <p className="text-12 leading-1.45 text-ink3">{foot}</p>}
    </section>
  );
}

type NeedsModelProps = { shell: Ready; pick: () => void; open: (place: Place) => void };

export function NoModel({ shell: { t }, pick, open }: NeedsModelProps) {
  const actions = [
    { words: t("models.pick"), go: pick },
    { words: t("discover.score.add_model"), go: () => open("models") },
  ];
  return <Alert icon="spark" title={t("casey.needs_model")} body={t("casey.model_line")} foot="" actions={actions} />;
}

/** The provider refused the key or the sign-in in its last call. */
export function Refused({ shell: { t }, known, pick, open }: NeedsModelProps & { known: KnownProvider }) {
  const actions = [
    { words: fixWords(t, known), go: () => open("models") },
    { words: t("models.pick"), go: pick },
  ];
  return <Alert isBad icon="key" title={whyNot(t, known)} body="" foot="" actions={actions} />;
}

/** Why the turn waits, and when it goes on by itself. */
export function Held({ shell, hold, open }: { shell: Ready; hold: Hold; open: (place: Place) => void }) {
  const { t, settings: { language } } = shell;
  const { reason, provider, waiting } = hold;
  const isBad = reason === "auth_failed";
  const isLimit = provider === null;
  const body = joined(provider === null ? "" : `${t(`models.name.${provider}`)}.`, goesOn(shell, hold));
  const actions = [{ words: t(isLimit ? "holds.raise" : "discover.score.add_model"), go: () => open(isLimit ? "usage" : "models") }];
  return <Alert isBad={isBad} icon={isBad ? "key" : "alert"} title={because(shell, hold)} body={body} foot={waiting === 0 ? "" : t("holds.waiting", { number: count(language, waiting) })} actions={actions} />;
}
