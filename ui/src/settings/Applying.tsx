import { useSyncExternalStore } from "react";
import type { ApplicationsStore } from "../applications/tracker";
import { badgeTone, toneOf } from "../discover/Score";
import { count, soon } from "../discover/words";
import { Switch } from "../Switch";
import type { Ready } from "../shell";
import { Card, Group, Row } from "./Card";
import { foot } from "./controls";

type Props = { shell: Ready; store: ApplicationsStore };

const scores = [95, 90, 85, 80, 75, 70, 65, 60, 55, 50] as const;

/** The lowest score that autopilot applies to. The slider runs from the highest to the lowest one. */
function MinimumScore({ shell: { t, picked, save, settings } }: { shell: Ready }) {
  const { autopilot_min_score: score } = picked;
  const number = (value: number): string => count(settings.language, value);
  const [most, least] = [number(scores[0]), number(scores[9])];
  return (
    <Row title={t("general.min_score")}>
      <div className="flex flex-[1_1_280px] flex-col gap-1.5">
        <div className="flex items-center gap-2.5">
          <span className="w-11 text-22 font-extrabold tracking-title">{number(score)}</span>
          <input
            type="range"
            min={0}
            max={9}
            value={scores.indexOf(score)}
            onChange={({ target }) => void save({ autopilot_min_score: scores[target.valueAsNumber] })}
            aria-label={t("general.min_score_of", { most, least })}
            aria-valuetext={number(score)}
            className="min-w-0 flex-1 accent-acc"
          />
          <span className={`rounded-full px-2.5 py-[3px] text-12 font-bold whitespace-nowrap ${badgeTone(score)}`}>{t(`general.${toneOf(score)}`)}</span>
        </div>
        <div className="flex justify-between text-11.5 text-ink3">
          <span>{t("general.targeted", { score: most })}</span>
          <span>{t("general.broad", { score: least })}</span>
        </div>
      </div>
    </Row>
  );
}

/** What autopilot did last and does next, or what it waits for. */
function Looks({ shell: { t, settings: { language } }, store }: Props) {
  const { list } = useSyncExternalStore(store.subscribe, store.read);
  if (list.phase !== "listed" || list.autopilot === null) return null;
  const { last_at, next_at, started, missing } = list.autopilot;
  const does = t("general.looks", { last: soon(language, last_at), next: soon(language, next_at), number: count(language, started) });
  return <p className={foot}>{missing === null ? does : t(`general.no_${missing}`)}</p>;
}

/** What the app may send with no click. */
export function Applying({ shell, store }: Props) {
  const { t, picked, save } = shell;
  return (
    <Group id="autopilot" title={t("casey.level.autopilot")}>
      <Card>
        <label className="block">
          <Row title={t("general.submits")} line={t("general.submits_line")}>
            <Switch on={picked.autopilot_apply} turn={(on) => void save({ autopilot_apply: on })} />
          </Row>
        </label>
        <MinimumScore shell={shell} />
      </Card>
      <Looks shell={shell} store={store} />
    </Group>
  );
}
