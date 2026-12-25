import { type ReactNode, useSyncExternalStore } from "react";
import type { ErrorCode, Hold, KnownProvider, LastTest, Provider, Route, Settings, TestAnswer } from "../api/types";
import { count, moment } from "../discover/words";
import { dollars } from "../dollars";
import { Failure } from "../Failure";
import type { Translate } from "../i18n/i18n";
import { Icon } from "../icons";
import { Select } from "../Select";
import type { Ready } from "../shell";
import { because, goesOn, joined } from "../usage/holds";
import type { UsageStore } from "../usage/store";
import { Card, Row } from "./Card";
import { exampleAddress, type Kept, listsWithoutKey, type ModelsStore } from "./models";

const quiet = "min-h-[34px] shrink-0 rounded-[9px] bg-panel px-[13px] text-[13px] font-semibold shadow-flat disabled:opacity-50";
const strong = "min-h-[34px] shrink-0 rounded-[9px] bg-acc px-3.5 text-[13px] font-bold text-white disabled:opacity-50";
const field = "h-[34px] w-full rounded-[9px] bg-fill px-3 text-[13px]";
const wantsANewKey: readonly (ErrorCode | null)[] = ["auth_failed", "key_missing"];

type Props = { shell: Ready; store: ModelsStore };
type WaitingProps = Props & { usage: UsageStore };
type Health = "none" | "untested" | "testing" | "ready" | "failed" | "paused";
const callsAtOnce: readonly Settings["scoring_cap"][] = [1, 2, 4, 8, 20, null];
const looks: Readonly<Record<Health, string>> = {
  none: "bg-fill text-ink2",
  untested: "bg-fill text-ink2",
  testing: "bg-accSoft text-accText",
  ready: "bg-goodSoft text-goodInk",
  failed: "bg-badSoft text-bad",
  paused: "bg-badSoft text-bad",
};

function healthOf({ connection }: KnownProvider, isPaused: boolean): Health {
  if (connection === null) return "none";
  if (isPaused) return "paused";
  switch (connection.last_test?.state) {
    case "queued":
    case "running":
    case "waiting":
      return "testing";
    case "succeeded":
      return "ready";
    case "failed":
      return "failed";
    default:
      return "untested";
  }
}

function costLine({ shell: { t, settings }, answer, pricesChecked }: { shell: Ready; answer: TestAnswer; pricesChecked: string }): string {
  const cost = answer.cost_usd === null ? "" : dollars(settings.language, answer.cost_usd);
  const date = new Intl.DateTimeFormat(settings.language, { dateStyle: "medium", timeZone: "UTC" }).format(new Date(pricesChecked));
  return t(`models.cost.${answer.cost_source}`, { cost, date });
}

function TestResult({ shell, test, pricesChecked }: { shell: Ready; test: LastTest; pricesChecked: string }) {
  const { t, settings } = shell;
  if (test.answer) {
    const { model, latency_ms } = test.answer;
    const time = new Intl.NumberFormat(settings.language, { style: "unit", unit: "second", maximumSignificantDigits: 2 }).format(latency_ms / 1000);
    return (
      <p className="text-[12.5px] leading-[1.45] text-goodInk">
        {`${t("models.answered", { model, time })} ${costLine({ shell, answer: test.answer, pricesChecked })}`}
      </p>
    );
  }
  if (test.state === "failed" && test.error_code) {
    return (
      <>
        <p className="text-[12.5px] leading-[1.45] text-bad">{t(test.error_code === "network" ? "models.unreachable" : `error.${test.error_code}`)}</p>
        <p className="font-mono text-[11.5px] text-ink2">
          <span dir="ltr">{test.error_code}</span>
        </p>
      </>
    );
  }
  return null;
}

function keyLine(t: Translate, { provider, connection }: KnownProvider): string {
  if (connection?.key_hint) return t("models.key_hint", { hint: connection.key_hint });
  if (connection?.has_key) return t("models.key_kept");
  return provider === "local" ? t("models.key_none") : t("error.key_missing");
}

function ConnectForm({ shell: { t }, store, known, form }: Props & { known: KnownProvider; form: NonNullable<Kept["form"]> }) {
  const { provider, connection, default_base_url } = known;
  const local = provider === "local";
  const own = connection !== null && connection.base_url !== default_base_url ? connection.base_url : "";
  return (
    <form
      aria-label={t(`models.name.${provider}`)}
      className="flex basis-full flex-col gap-3 pt-1"
      onSubmit={(event) => {
        event.preventDefault();
        const data = new FormData(event.currentTarget);
        store.connect({ provider, key: String(data.get("key")), base_url: String(data.get("base_url")) });
      }}
    >
      {form.error !== undefined && <Failure t={t} title={t("models.unsaved")} error={form.error} />}
      <label className="flex flex-col gap-1 text-[12.5px] font-semibold text-ink2">
        {t(local ? "models.key_optional" : "models.key")}
        <input name="key" type="password" autoComplete="off" autoFocus={!local} readOnly={form.saving} dir="ltr" className={field} />
      </label>
      <label className="flex flex-col gap-1 text-[12.5px] font-semibold text-ink2">
        {t("models.address")}
        <input
          name="base_url"
          type="text"
          inputMode="url"
          autoComplete="off"
          spellCheck={false}
          autoFocus={local}
          readOnly={form.saving}
          dir="ltr"
          defaultValue={own}
          placeholder={default_base_url ?? exampleAddress}
          className={field}
        />
      </label>
      <p className="flex items-center gap-2 text-[12.5px] text-mute">
        <Icon name="lock" size={14} />
        {t("models.key_note")}
      </p>
      <div className="flex justify-end gap-2">
        <button type="button" disabled={form.saving} onClick={() => store.edit(undefined)} className={quiet}>
          {t("resume.cancel")}
        </button>
        <button type="submit" disabled={form.saving} className={strong}>
          {t("resume.save")}
        </button>
      </div>
    </form>
  );
}

function Buttons({ shell: { t }, store, known, health, holds, retry }: Props & { known: KnownProvider; health: Health; holds: readonly Hold[]; retry: () => void }) {
  const { provider, connection } = known;
  const name = t(`models.name.${provider}`);
  const named = (words: string): string => `${words}, ${name}`;
  const edit = (): void => store.edit(provider);
  if (connection === null) {
    return (
      <button type="button" aria-label={named(t("models.set_up"))} onClick={edit} className={quiet}>
        {t("models.set_up")}
      </button>
    );
  }
  const newKey = !connection.has_key && provider !== "local" ? true : wantsANewKey.includes(connection.last_test?.error_code ?? null) || holds.some(({ reason }) => reason === "auth_failed");
  const change = t(newKey ? "models.new_key" : "models.change");
  return (
    <>
      {holds.length > 0 && (
        <button type="button" aria-label={named(t("failed.retry"))} onClick={retry} className={quiet}>
          {t("failed.retry")}
        </button>
      )}
      <button type="button" aria-label={named(t("models.test"))} disabled={health === "testing"} onClick={() => store.test(provider)} className={quiet}>
        {t("models.test")}
      </button>
      <button type="button" aria-label={named(change)} onClick={edit} className={newKey ? strong : quiet}>
        {change}
      </button>
      <button type="button" aria-label={named(t("models.remove"))} onClick={() => store.disconnect(provider)} className={quiet}>
        {t("models.remove")}
      </button>
    </>
  );
}

/** What the calls to this provider wait for, and what the provider said. */
function Waits({ shell, hold }: { shell: Ready; hold: Hold }) {
  const { reason, model, detail, waiting } = hold;
  const waits = waiting === 0 ? "" : shell.t("holds.waiting", { number: count(shell.settings.language, waiting) });
  return (
    <>
      <p className="text-[12.5px] leading-[1.45] text-bad">{joined(because(shell, hold), goesOn(shell, hold), waits)}</p>
      <p className="font-mono text-[11.5px] wrap-anywhere text-ink2">
        <span dir="ltr">{[reason, model, detail].filter((part) => part !== null && part !== "").join(" · ")}</span>
      </p>
    </>
  );
}

function ProviderRow({ shell, store, usage, known, kept }: WaitingProps & { known: KnownProvider; kept: Kept }) {
  const { t, settings } = shell;
  const state = useSyncExternalStore(usage.subscribe, usage.read);
  const { provider, connection, default_base_url } = known;
  const holds = connection === null ? [] : state.holds.filter((hold) => hold.provider === provider);
  const paused = holds.find(({ model }) => model === null);
  const health = healthOf(known, paused !== undefined);
  const until = paused?.until ?? null;
  const pill = until === null ? t(`models.state.${health}`) : t("models.paused_until", { when: moment(settings.language, until) });
  const form = kept.form?.provider === provider ? kept.form : undefined;
  return (
    <li className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      <span className={`grid size-[30px] shrink-0 place-items-center rounded-[9px] ${connection ? "bg-accSoft text-accText" : "bg-fill text-ink3"}`}>
        <Icon name={provider === "local" ? "window" : "key"} size={16} />
      </span>
      <div className="min-w-0 flex-[1_1_200px]">
        <p className="flex flex-wrap items-center gap-2 text-[14.5px] font-semibold">
          {t(`models.name.${provider}`)}
          <span className={`rounded-full px-[9px] py-[3px] text-[11.5px] font-bold ${looks[health]}`}>{pill}</span>
        </p>
        {connection && <p className="mt-0.5 text-[12.5px] leading-[1.45] text-ink3">{keyLine(t, known)}</p>}
        {connection && connection.base_url !== default_base_url && (
          <p className="text-[12.5px] leading-[1.45] wrap-anywhere text-ink3">
            <span dir="ltr">{connection.base_url}</span>
          </p>
        )}
        {holds.map((hold) => (
          <Waits key={hold.model} shell={shell} hold={hold} />
        ))}
        {state.failed?.provider === provider && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
        <div role="status">{connection?.last_test && <TestResult shell={shell} test={connection.last_test} pricesChecked={kept.pricesChecked} />}</div>
      </div>
      {!form && <Buttons shell={shell} store={store} known={known} health={health} holds={holds} retry={() => usage.retry(provider)} />}
      {form && <ConnectForm shell={shell} store={store} known={known} form={form} />}
    </li>
  );
}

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

function RouteRow({ shell: { t }, store, route, kept }: Props & { route: Route; kept: Kept }) {
  const { kind, provider, model } = route;
  const work = t(`models.work.${kind}`);
  const connected = kept.providers.filter(({ connection }) => connection !== null).map((known) => known.provider);
  const list = provider === null ? undefined : kept.lists[provider];
  const listed = list?.phase === "listed" ? list.models : [];
  const models = model === null || listed.includes(model) ? listed : [model, ...listed];
  const onlyOne = connected.length === 1 && provider === connected[0];
  return (
    <li className="flex flex-wrap items-center gap-[11px] border-t border-line px-[15px] py-3 first:border-t-0">
      <p className="min-w-0 flex-[1_1_160px] text-[14.5px] font-semibold">{work}</p>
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

function Group({ id, title, children }: { id: string; title: string; children: ReactNode }) {
  return (
    <section aria-labelledby={id} className="flex shrink-0 flex-col gap-2">
      <h3 id={id} className="text-[11px] font-bold tracking-[.09em] text-mute uppercase">
        {title}
      </h3>
      {children}
    </section>
  );
}

type OpenedProps = Props & { children: (kept: Kept) => ReactNode };

function Opened({ shell: { t }, store, children }: OpenedProps) {
  const state = useSyncExternalStore(store.subscribe, store.read);
  if (state.phase === "loading") return <div aria-busy="true" className="h-[320px] shrink-0 rounded-2xl bg-fill" />;
  if (state.phase === "unopened") {
    return <Failure t={t} title={t("models.unopened")} error={state.error} again={t("failed.retry")} retry={store.open} />;
  }
  return (
    <>
      {state.failed && <Failure t={t} title={t("models.failed")} error={state.failed.error} />}
      {children(state)}
    </>
  );
}

function ProviderList({ shell, store, usage, kept }: WaitingProps & { kept: Kept }) {
  const { t } = shell;
  return (
    <Group id="providers" title={t("models.providers")}>
      <Card>
        <ul>
          {kept.providers.map((known) => (
            <ProviderRow key={known.provider} shell={shell} store={store} usage={usage} known={known} kept={kept} />
          ))}
        </ul>
      </Card>
      <p className="text-[12.5px] text-mute">{t("models.providers_foot")}</p>
    </Group>
  );
}

function CallsAtOnce({ shell: { t, settings, picked, save } }: { shell: Ready }) {
  return (
    <Group id="waits" title={t("models.waits")}>
      <Card>
        <Row title={t("models.at_once")} titleId="at_once" line={t("models.at_once_line")}>
          <div className="w-[160px]">
            <Select labelledBy="at_once" value={String(picked.scoring_cap)} pick={(value) => void save({ scoring_cap: callsAtOnce.find((cap) => String(cap) === value) ?? null })}>
              {callsAtOnce.map((cap) => (
                <option key={cap} value={String(cap)}>
                  {cap === null ? t("usage.no_limit") : count(settings.language, cap)}
                </option>
              ))}
            </Select>
          </div>
        </Row>
      </Card>
    </Group>
  );
}

/** The AI providers the user connects. */
export function Providers(props: WaitingProps) {
  return <Opened {...props}>{(kept) => <ProviderList {...props} kept={kept} />}</Opened>;
}

/** The AI providers the user connects, which model does each kind of work, and how many calls run at once. */
export function AiModels(props: WaitingProps) {
  const { shell, store } = props;
  return (
    <Opened {...props}>
      {(kept) => (
        <>
          <ProviderList {...props} kept={kept} />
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
          <CallsAtOnce shell={shell} />
        </>
      )}
    </Opened>
  );
}
