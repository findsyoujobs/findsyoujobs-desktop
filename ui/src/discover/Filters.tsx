import type { Workplace } from "../api/types";
import { Dialog } from "../Dialog";
import { Hint } from "../Hint";
import { Icon } from "../icons";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { chosen, pill } from "../pill";
import { type DiscoverStore, noFilters, type Shown, type View } from "./store";
import { count, daysWords, unclearWords } from "./words";

const spans = [null, 1, 7, 30] as const;
const scores = [null, 60, 75, 85] as const;
const workplaces = ["remote", "hybrid", "onsite"] as const satisfies readonly Workplace[];

type Props = { shell: Ready; store: DiscoverStore; view: View };
type On = { name: string; off: Partial<View> };

/** The filters that are on, each with the change that turns it off. */
export function filtersOn({ t, settings }: Ready, { days, without, onlyWithPay, hideUnclear, minScore }: View): On[] {
  return [
    ...(days === null ? [] : [{ name: `${t("discover.within")}: ${daysWords(settings.language, days)}`, off: { days: null } }]),
    ...(minScore === null ? [] : [{ name: t("discover.score.chip", { score: count(settings.language, minScore) }), off: { minScore: null } }]),
    ...workplaces
      .filter((workplace) => without.includes(workplace))
      .map((workplace) => ({
        name: t("discover.without", { place: t(`discover.workplace.${workplace}`) }),
        off: { without: without.filter((other) => other !== workplace) },
      })),
    ...(onlyWithPay ? [{ name: t("discover.lists_pay"), off: { onlyWithPay: false } }] : []),
    ...(hideUnclear ? [{ name: t("discover.unclear.none"), off: { hideUnclear: false } }] : []),
  ];
}

export function Chips({ shell, store, view }: Props) {
  return filtersOn(shell, view).map(({ name, off }) => (
    <button
      key={name}
      type="button"
      aria-label={shell.t("discover.remove", { filter: name })}
      title={shell.t("discover.remove", { filter: name })}
      onClick={() => store.look(off)}
      className="flex min-h-7 items-center gap-1 rounded-full bg-fill ps-2.5 pe-1.5 text-12.5 font-medium text-ink2"
    >
      {name}
      <Icon name="x" size={13} />
    </button>
  ));
}

export function Filters({ shell, store, view, list, wide, close }: Props & { list: Shown["list"]; wide: boolean; close: () => void }) {
  const { t, settings } = shell;
  const { language } = settings;
  return (
    <Dialog
      name={t("discover.filters")}
      close={close}
      popover
      panel={`absolute top-[132px] w-80 rounded-[14px] ${wide ? "start-[260px]" : "start-[84px]"}`}
    >
      <div className="flex flex-col gap-4 p-4">
        <h2 className="text-15 font-extrabold">{t("discover.filters")}</h2>
        <fieldset>
          <legend className="float-start w-full pb-1.5 text-12 font-bold text-ink3">{t("discover.within")}</legend>
          <div className="clear-both flex flex-wrap gap-1.5">
            {spans.map((days) => (
              <button key={days} type="button" aria-pressed={view.days === days} onClick={() => store.look({ days })} className={`${pill} text-12 ${chosen(view.days === days)}`}>
                {days === null ? t("discover.any") : daysWords(language, days)}
              </button>
            ))}
          </div>
        </fieldset>
        {list.older > 0 && (
          <Hint words={t("discover.older_tip")}>
            {(id) => (
              <label className="flex items-center justify-between gap-3 text-13 font-semibold">
                {t("discover.older")}
                <Switch on={view.older} describedBy={id} turn={(older) => store.look({ older })} />
              </label>
            )}
          </Hint>
        )}
        <fieldset>
          <legend className="float-start w-full pb-1.5 text-12 font-bold text-ink3">{t("discover.score.at_least")}</legend>
          <div className="clear-both flex flex-wrap gap-1.5">
            {scores.map((minScore) => (
              <button
                key={minScore}
                type="button"
                aria-pressed={view.minScore === minScore}
                onClick={() => store.look({ minScore })}
                className={`${pill} text-12 ${chosen(view.minScore === minScore)}`}
              >
                {minScore === null ? t("discover.any") : count(language, minScore)}
              </button>
            ))}
          </div>
          <p className="pt-1.5 text-11.5 text-mute">{t("discover.score.stay")}</p>
        </fieldset>
        <fieldset>
          <legend className="float-start w-full pb-1.5 text-12 font-bold text-ink3">{t("discover.where")}</legend>
          <div className="clear-both flex flex-wrap gap-1.5">
            {workplaces.map((workplace) => {
              const on = !view.without.includes(workplace);
              const without = on ? [...view.without, workplace] : view.without.filter((other) => other !== workplace);
              return (
                <button
                  key={workplace}
                  type="button"
                  aria-pressed={on}
                  onClick={() => store.look({ without })}
                  className={`${pill} flex items-center gap-1.5 text-12.5 ${chosen(on)}`}
                >
                  <Icon name={on ? "check" : "plus"} size={13} />
                  {t(`discover.workplace.${workplace}`)}
                </button>
              );
            })}
          </div>
          <p className="pt-1.5 text-11.5 text-mute">{t("discover.where_stay")}</p>
        </fieldset>
        <label className="flex items-center justify-between gap-3 text-13 font-semibold">
          {t("discover.only_pay")}
          <Switch on={view.onlyWithPay} turn={(onlyWithPay) => store.look({ onlyWithPay })} />
        </label>
        <div>
          <label className="flex items-center justify-between gap-3 text-13 font-semibold">
            {t("discover.unclear.show")}
            <Switch on={!view.hideUnclear} turn={(on) => store.look({ hideUnclear: !on })} />
          </label>
          <p className="pt-1.5 text-11.5 text-mute">{t("discover.unclear.means")}</p>
          {list.unclear > 0 && <p className="pt-1.5 text-11.5 text-mute">{unclearWords(t, language, list, 0)}</p>}
        </div>
        <div className="flex items-center gap-2 border-t border-line pt-3">
          <p role="status" className="min-w-0 flex-1 text-12.5 text-mute">
            {t("discover.shows", { shown: count(language, list.counts.all), all: count(language, list.unfiltered) })}
          </p>
          <button type="button" onClick={() => store.look({ ...noFilters, older: false })} className="min-h-[34px] rounded-[9px] bg-fill px-3 text-13 font-semibold">
            {t("discover.clear")}
          </button>
          <button type="button" onClick={close} className="min-h-[34px] rounded-[9px] bg-acc px-3.5 text-13 font-bold text-white">
            {t("discover.done")}
          </button>
        </div>
      </div>
    </Dialog>
  );
}
