import { useSyncExternalStore } from "react";
import type { ScanEvery } from "../api/types";
import { brokenScan, type DiscoverStore, type Shown } from "../discover/store";
import { count, lasted, nextScan } from "../discover/words";
import { Segments } from "../Segments";
import { Card, Group, Row } from "../settings/Card";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import type { WantedStore } from "./store";

type Props = { shell: Ready; store: WantedStore; discover: DiscoverStore };

/** When the next scan is, and what the newest one that read a job board did. */
function lines({ t, settings: { language } }: Ready, shown: Shown): string {
  const { going, good } = shown.scans;
  if (going !== undefined) return t("discover.scanning");
  const next = nextScan(t, language, shown);
  if (good === undefined || good.started_at === null || good.finished_at === null || shown.lastScan === null || brokenScan(shown) === good) return next;
  const { read, new_jobs } = shown.lastScan;
  return joined(next, t("wanted.last_scan", { number: count(language, read), time: lasted(language, good.finished_at - good.started_at), found: count(language, new_jobs) }));
}

/** How often the app looks for new jobs by itself. */
export function Schedule({ shell, store, discover }: Props) {
  const { t } = shell;
  const state = useSyncExternalStore(store.subscribe, store.read);
  const { jobs } = useSyncExternalStore(discover.subscribe, discover.read);
  if (state.phase !== "kept") return null;
  const choice = (value: ScanEvery): { value: ScanEvery; words: string } => ({ value, words: t(`wanted.every.${value}`) });
  return (
    <Group id="how-often" title={t("wanted.how_often")}>
      <Card>
        <Row title={t("wanted.look")} titleId="scan-every" line={jobs.phase === "shown" ? lines(shell, jobs) : undefined}>
          <Segments
            name="scan-every"
            labelledBy="scan-every"
            value={state.prefs.scan_every}
            segments={[choice("hour"), choice("four_hours"), choice("day"), choice("app_open"), choice("off")]}
            pick={(scan_every) => store.save({ scan_every })}
          />
        </Row>
      </Card>
    </Group>
  );
}
