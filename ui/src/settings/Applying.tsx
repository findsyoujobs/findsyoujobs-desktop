import { Switch } from "../Switch";
import type { Ready } from "../shell";
import { Card, Group, Row } from "./Card";

/** What the app does with no click of the candidate's. */
export function Applying({ shell: { t, picked, save } }: { shell: Ready }) {
  return (
    <Group id="autopilot" title={t("casey.level.autopilot")}>
      <Card>
        <label className="block">
          <Row title={t("general.submits")} line={t("general.submits_line")}>
            <Switch on={picked.autopilot_apply} turn={(on) => void save({ autopilot_apply: on })} />
          </Row>
        </label>
        <label className="block border-t border-line">
          <Row title={t("general.waits")} line={t("general.waits_line")}>
            <Switch on={picked.human_in_the_loop} turn={(on) => void save({ human_in_the_loop: on })} />
          </Row>
        </label>
      </Card>
    </Group>
  );
}
