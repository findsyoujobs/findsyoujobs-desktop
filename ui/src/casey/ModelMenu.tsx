import type { KnownProvider } from "../api/types";
import { Icon } from "../icons";
import { isRefused, type Kept, type ModelsStore, works } from "../settings/models";
import { Opened } from "../settings/Opened";
import { fixWords, Tile, whyNot } from "../settings/Providers";
import type { Ready } from "../shell";
import { joined } from "../usage/holds";
import { Menu } from "./Menu";
import { chatRoute } from "./model";

/** The most models that a provider shows here. The settings show the rest. */
const most = 8;

type ModelProps = { shell: Ready; store: ModelsStore; kept: Kept; settle: () => void; close: () => void };

function ProviderRow({ shell: { t }, store, kept, settle, close, known }: ModelProps & { known: KnownProvider }) {
  const { provider, company, connection, billing } = known;
  const name = t(`models.name.${provider}`);
  const route = chatRoute(kept);
  const list = kept.lists[provider];
  const models = list?.phase === "listed" && list.models.length <= most ? list.models : [];
  const isReady = connection !== null && works(known);
  const pays = t(billing === "per_call" ? "models.pays" : billing === "plan" ? "models.plan_pays" : "models.key_none");
  const line = connection === null ? t("models.state.unset") : isReady ? joined(`${t("models.state.ready")}.`, pays) : whyNot(t, known);
  const fix = isReady ? (models.length === 0 ? t("models.pick") : undefined) : fixWords(t, known);
  return (
    <div role="group" aria-label={name} className="flex flex-col gap-[5px]">
      <div className="flex items-center gap-2">
        <Tile company={company} small />
        <div className="min-w-0 flex-1">
          <p className="text-12.5 font-bold">{name}</p>
          <p className={`text-11.5 leading-1.4 ${isReady ? "text-goodInk" : isRefused(known) ? "text-bad" : "text-mute"}`}>{line}</p>
        </div>
        {fix !== undefined && (
          <button type="button" role="menuitem" onClick={settle} className="h-[26px] shrink-0 rounded-[7px] bg-panel px-[9px] text-12 font-semibold ring-1 ring-line">
            {fix}
          </button>
        )}
      </div>
      {isReady && models.length > 0 && (
        <div className="flex flex-col gap-[3px] ps-[34px]">
          {models.map((model) => {
            const isOn = route?.provider === provider && route.model === model;
            return (
              <button
                key={model}
                type="button"
                role="menuitemradio"
                aria-checked={isOn}
                onClick={() => {
                  store.route({ kind: "chat", provider, model });
                  close();
                }}
                className={`flex items-center gap-2 rounded-[9px] px-[9px] py-1.5 text-start text-12.5 ${isOn ? "bg-accSoft font-bold text-accText" : "font-semibold"}`}
              >
                <span className="min-w-0 flex-1 break-words">{model}</span>
                {isOn && <Icon name="check" size={14} />}
              </button>
            );
          })}
        </div>
      )}
    </div>
  );
}

function usable({ providers }: Kept): KnownProvider[] {
  const isConnected = ({ connection }: KnownProvider): boolean => connection !== null;
  const supported = providers.filter(({ is_supported }) => is_supported);
  return [...supported.filter(isConnected), ...supported.filter((known) => !isConnected(known))];
}

/** Which model answers for Casey. The connected providers come first. `settle` opens the settings of the AI models. */
export function ModelMenu(props: Omit<ModelProps, "kept">) {
  const { shell, store, close } = props;
  return (
    <Menu name={shell.t("casey.model_title")} foot={shell.t("casey.model_foot")} close={close}>
      <Opened shell={shell} store={store}>
        {(kept) => (
          <div className="flex flex-col gap-2.5">
            {usable(kept).map((known) => (
              <ProviderRow key={known.provider} {...props} kept={kept} known={known} />
            ))}
          </div>
        )}
      </Opened>
    </Menu>
  );
}
