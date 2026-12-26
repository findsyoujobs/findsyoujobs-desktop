import type { ReactNode } from "react";
import type { Provider, Route, Settings } from "../api/types";
import { count } from "../discover/words";
import { Failure } from "../Failure";
import { Icon } from "../icons";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { Switch } from "../Switch";
import { joined } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Card, Group, Row } from "./Card";
import { readCost } from "./cost";
import { type Kept, listsWithoutKey, type ModelsStore } from "./models";
import { Opened } from "./Opened";
import { ProviderList } from "./Providers";

type Props = { shell: Ready; store: ModelsStore };
const callsAtOnce: readonly Settings["scoring_cap"][] = [1, 2, 4, 8, 20, null];

type MenuProps = { name: string; value: string; disabled: boolean; pick: (value: string) => void; children: ReactNode };

function Menu({ name, value, disabled, pick, children }: MenuProps) {
  return (
    <div className="relative min-w-0 flex-[0_1_210px]">
      <select
        aria-label={name}
        value={value}
        disabled={disabled}
        onChange={(event) => pick(event.target.value)}
        className="h-[34px] w-full appearance-none truncate rounded-[9px] bg-fill ps-3 pe-8 text-[13px] font-semibold disabled:opacity-60"
      >
        {children}
      </select>
      <span className="pointer-events-none absolute inset-y-0 end-2.5 grid place-items-center text-ink3">
        <Icon name="down" size={15} />
      </span>
    </div>
  );
}

function RouteRow({ shell, store, route, kept }: Props & { route: Route; kept: Kept }) {
  const { t } = shell;
  const { kind, provider, model } = route;
  const work = t(`models.work.${kind}`);
  const connected = kept.providers.filter(({ connection }) => connection !== null).map((known) => known.provider);
  const list = provider === null ? undefined : kept.lists[provider];
  const listed = list?.phase === "listed" ? list.models : [];
  const models = model === null || listed.includes(model) ? listed : [model, ...listed];
  const onlyOne = connected.length === 1 && provider === connected[0];
  const reads = kind === "extract" && kept.resumeWaits && connected.length > 0;
  return (
    <li className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      <div className="min-w-0 flex-[1_1_160px]">
        <p className="text-[14.5px] font-semibold">{work}</p>
        {reads && <p className="text-[12.5px] leading-[1.45] text-mute">{joined(t("models.work_reads"), readCost(shell, kept.providers.find((known) => known.provider === provider)))}</p>}
      </div>
      <Menu
        name={t("models.provider_of", { work })}
        value={provider ?? ""}
        disabled={connected.length === 0 || onlyOne}
        pick={(value) => store.route({ kind, provider: connected.find((name) => name === value) ?? null })}
      >
        <option value="">{t("models.off")}</option>
        {connected.map((name) => (
          <option key={name} value={name}>
            {t(`models.name.${name}`)}
          </option>
        ))}
      </Menu>
      <Menu name={t("models.model_of", { work })} value={model ?? ""} disabled={models.length === 0} pick={(value) => store.route({ kind, provider, model: value })}>
        {model === null && (
          <option value="" disabled>
            {t(models.length === 0 ? "models.no_model" : "models.pick")}
          </option>
        )}
        {models.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
      </Menu>
    </li>
  );
}

function Unlisted({ shell: { t }, store, kept }: Props & { kept: Kept }) {
  const failed = (Object.keys(kept.lists) as Provider[]).flatMap((provider) => {
    const list = kept.lists[provider];
    const used = kept.providers.some((known) => known.provider === provider && known.connection !== null);
    return used && list?.phase === "unlisted" ? [{ provider, error: list.error }] : [];
  });
  return failed.map(({ provider, error }) => (
    <Failure
      key={provider}
      t={t}
      title={t("models.unlisted", { name: t(`models.name.${provider}`) })}
      error={error}
      again={t("failed.retry")}
      retry={() => store.list(provider)}
    />
  ));
}

function WaitForTest({ shell: { t }, kept }: { shell: Ready; kept: Kept }) {
  const waiting = kept.providers.filter((known) => known.connection !== null && !listsWithoutKey(known) && kept.lists[known.provider] === undefined);
  return waiting.map(({ provider }) => (
    <p key={provider} className="text-[12.5px] text-mute">
      {t("models.after_test", { name: t(`models.name.${provider}`) })}
    </p>
  ));
}

function CallsAtOnce({ shell: { t, settings, picked, save }, kept }: { shell: Ready; kept: Kept }) {
  const scorer = kept.routes.find(({ kind }) => kind === "score")?.provider;
  const most = kept.providers.find(({ provider }) => provider === scorer)?.command?.most_at_once ?? null;
  const offered = callsAtOnce.filter((cap) => most === null || (cap !== null && cap <= most));
  const chosen = offered.includes(picked.scoring_cap) ? picked.scoring_cap : most;
  const line = most === null ? t("models.at_once_line") : t("models.at_once_plan", { most: count(settings.language, most) });
  return (
    <Row title={t("models.at_once")} titleId="at_once" line={line}>
      <div className="w-[160px]">
        <Select labelledBy="at_once" value={String(chosen)} pick={(value) => void save({ scoring_cap: callsAtOnce.find((cap) => String(cap) === value) ?? null })}>
          {offered.map((cap) => (
            <option key={cap} value={String(cap)}>
              {cap === null ? t("usage.no_limit") : count(settings.language, cap)}
            </option>
          ))}
        </Select>
      </div>
    </Row>
  );
}

/** Whether the app may pay for calls once a plan is used up. */
function ExtraUsage({ shell: { t, picked, save }, store, usage }: Props & { usage: UsageStore }) {
  async function allow(isAllowed: boolean): Promise<void> {
    if (!(await save({ extra_usage_allowed: isAllowed }))) return;
    usage.refresh();
    store.load();
  }

  return (
    <label className="block border-t border-line">
      <Row title={t("models.extra")} line={t("models.extra_line")}>
        <Switch on={picked.extra_usage_allowed} turn={(on) => void allow(on)} />
      </Row>
    </label>
  );
}

/** The AI providers the user connects, which model does each kind of work, how many calls run at once, and whether a plan may cost extra. */
export function AiModels({ usage, ...props }: Props & { usage: UsageStore }) {
  const { shell, store } = props;
  return (
    <Opened {...props}>
      {(kept) => (
        <>
          <ProviderList {...props} usage={usage} kept={kept} />
          <Group id="routes" title={shell.t("models.routes")}>
            <Unlisted shell={shell} store={store} kept={kept} />
            <Card>
              <ul>
                {kept.routes.map((route) => (
                  <RouteRow key={route.kind} shell={shell} store={store} route={route} kept={kept} />
                ))}
              </ul>
            </Card>
            <WaitForTest shell={shell} kept={kept} />
          </Group>
          <Group id="waits" title={shell.t("models.waits")}>
            <Card>
              <CallsAtOnce shell={shell} kept={kept} />
              {kept.providers.some(({ command, connection }) => command !== null && connection !== null) && <ExtraUsage {...props} usage={usage} />}
            </Card>
          </Group>
        </>
      )}
    </Opened>
  );
}
