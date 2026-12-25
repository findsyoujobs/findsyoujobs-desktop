import type { Ready } from "../shell";
import { Card, Row } from "./Card";

export function About({ shell: { t, info, system } }: { shell: Ready }) {
  const chip = system === "macos" && info.arch === "aarch64" ? "Apple silicon" : info.arch;
  return (
    <div>
      <Card>
        <Row
          icon="info"
          accent
          title={t("about.version", { version: info.version })}
          line={`${t(`about.build.${info.build}`)} ${t(`about.system.${system}`, { chip })}`}
        />
        <Row icon="doc" title={t("about.licence")} line={t("about.licence_name")} />
        <Row icon="people" title={t("about.credits")} line={`${t("about.fonts")} ${t("about.data")}`} />
      </Card>
      <p className="px-0.5 pt-2 text-[12px] text-ink3">{t("about.no_server")}</p>
    </div>
  );
}
